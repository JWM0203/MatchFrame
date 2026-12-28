import os,pathlib,time,json
P=pathlib.Path
root=P(__file__).resolve().parent.parent
os.environ['TF_CPP_MIN_LOG_LEVEL']='2'
os.environ['TF_NUM_INTRAOP_THREADS']='6'
os.environ['TF_NUM_INTEROP_THREADS']='1'
import tensorflow as tf
import numpy as np

import hashlib,subprocess
assert hashlib.md5((root/'resnet152.h5').read_bytes()).hexdigest()=='ee4c566cf9a93f14d82f913c2dc6dd0c'
m=tf.keras.applications.resnet.ResNet152(weights=None,include_top=False,pooling='avg')
m.load_weights(str(root/'resnet152.h5'))
vals={}
for layer in m.layers:
 w=layer.get_weights()
 if not w:continue
 if isinstance(layer,tf.keras.layers.Conv2D):
  assert len(w)==2
  vals[layer.name+'.weight']=w[0].transpose(3,2,0,1).copy()
  vals[layer.name+'.bias']=w[1]
 elif isinstance(layer,tf.keras.layers.BatchNormalization):
  assert len(w)==4
  for s,a in zip(['weight','bias','running_mean','running_var'],w):vals[layer.name+'.'+s]=a
 else:raise AssertionError(layer.name)
np.savez("resnet152-keras.npz",**vals)
print('converted',len(vals),list(vals)[:14],flush=True)
video=P(os.environ.get('MATCHFRAME_REFERENCE_CLIP',''))
if not video.is_file():
 print("Short demo unavailable, checkpoint tensor export complete.")
 raise SystemExit(0)
x=np.frombuffer(subprocess.check_output(['ffmpeg','-v','error','-i',str(video),'-vf','fps=2:start_time=0:round=down,scale=398:224:flags=area,crop=224:224','-pix_fmt','bgr24','-f','rawvideo','-']),np.uint8).reshape(-1,224,224,3)
np.save('demo-bgr.npy',x)
x=tf.keras.applications.resnet.preprocess_input(x.astype('float32'))
t=time.perf_counter()
features=[]
for i in range(0,len(x),16):
 features.append(m(x[i:i+16],training=False).numpy())
y=np.concatenate(features)
print('tf feat',time.perf_counter()-t,len(x),y.shape,y.mean(),flush=True)
np.save('demo-tf.npy',y)
