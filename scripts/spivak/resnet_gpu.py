"""Streaming Keras ResNet152 avg-pool feature extraction using torch/CUDA."""
import torch, torch.nn as nn
import torch.nn.functional as F
import numpy as np
import time,sys,subprocess,argparse,json
from pathlib import Path as P
root=P(__file__).resolve().parent
def bnconv(p,name,stride=1):
    a,b=name+'_conv.',name+'_bn.'
    raw=p[a+'weight'];offset=p[a+'bias']
    gain=p[b+'weight']/np.sqrt(p[b+'running_var']+1.001e-5)
    w=raw*gain[:,None,None,None];bias=(offset-p[b+'running_mean'])*gain+p[b+'bias']
    c=nn.Conv2d(w.shape[1],w.shape[0],w.shape[2],stride=stride,padding=w.shape[2]//2)
    c.weight=nn.Parameter(torch.from_numpy(w));c.bias=nn.Parameter(torch.from_numpy(bias))
    return c
class Bottleneck(nn.Module):
    def __init__(self,p,i,j):
        super().__init__()
        name=f'conv{i}_block{j}'
        stride=2 if i>2 and j==1 else 1
        self.res=nn.Identity() if j>1 else bnconv(p,name+'_0',stride)
        self.main=nn.Sequential(bnconv(p,name+'_1',stride),nn.ReLU(),bnconv(p,name+'_2'),nn.ReLU(),bnconv(p,name+'_3'))
    def forward(self,x):return F.relu(self.res(x)+self.main(x))
class Extractor(nn.Module):
    def __init__(self,p):
        super().__init__()
        self.model=nn.Sequential(bnconv(p,'conv1',2),nn.ReLU(),nn.MaxPool2d(3,stride=2,padding=1),
            *(Bottleneck(p,i,j) for i,n in enumerate([3,8,36,3],2) for j in range(1,n+1)))
        self.register_buffer('mean',torch.tensor([103.939,116.779,123.68]))
    def forward(self,bgr):
        x=(bgr.float().flip(-1)-self.mean).permute(0,3,1,2)
        return self.model(x).float().mean((-1,-2))
def batches(path,bs,rgb=False):
    cmd=['ffmpeg','-hide_banner','-nostdin','-loglevel','error','-threads','6','-i',str(path),'-vf','fps=2:start_time=0:round=down,scale=224:224:force_original_aspect_ratio=increase:flags=area,crop=224:224','-an','-sn','-dn','-pix_fmt','rgb24' if rgb else 'bgr24','-f','rawvideo','-']
    with subprocess.Popen(cmd,stdout=subprocess.PIPE,bufsize=224*224*3*bs) as p:
        while True:
            b=p.stdout.read(bs*224*224*3)
            if not b:break
            yield np.frombuffer(b,dtype=np.uint8).reshape(-1,224,224,3).copy()
        if p.wait():raise RuntimeError('FFmpeg decode failed')
def main():
    ap=argparse.ArgumentParser()
    ap.add_argument('file');ap.add_argument('out')
    ap.add_argument('--batch',type=int,default=48);ap.add_argument('--fp32',action='store_true')
    ap.add_argument('--rgb',action='store_true');ap.add_argument('--test',action='store_true')
    a=ap.parse_args()
    torch.set_num_threads(4)
    torch.backends.cudnn.allow_tf32=False;torch.backends.cuda.matmul.allow_tf32=False
    t=time.perf_counter()
    with np.load(root/'resnet152-keras.npz',allow_pickle=False) as vals:
        m=Extractor(vals).eval().to(memory_format=torch.channels_last,device='cuda')
    load=time.perf_counter()-t
    features=[];run=0;count=0
    with torch.inference_mode(),torch.autocast('cuda',enabled=not a.fp32):
        if a.test:
            x=np.load('demo-bgr.npy',allow_pickle=False)[:8]
            ref=np.load('demo-tf.npy',allow_pickle=False)[:8]
            res=m(torch.from_numpy(x).cuda()).cpu().numpy()
            print('diff',np.max(abs(res-ref)),np.mean(abs(res-ref)),np.corrcoef(ref.ravel(),res.ravel())[0,1],flush=True)
            assert np.corrcoef(ref.ravel(),res.ravel())[0,1]>.9999
        for b in batches(a.file,a.batch,a.rgb):
            tic=time.perf_counter()
            y=m(torch.from_numpy(b).cuda()).cpu().numpy()
            run+=time.perf_counter()-tic
            features.append(y);count+=len(y)
            if count%(a.batch*10)==0:print(f'frames {count}, elapsed {time.perf_counter()-t:.2f}s',flush=True)
    result=np.concatenate(features,axis=0)
    np.save(a.out+'.npy',result)
    stats={'frames':len(result),'load':load,'compute':run,'wall':time.perf_counter()-t,'amp':not a.fp32,'rgb_input':a.rgb}
    P(a.out+'-timing.json').write_text(json.dumps(stats),encoding='utf8')
    print(stats)
if __name__=='__main__':main()
