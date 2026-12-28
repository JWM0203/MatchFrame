from resnet_gpu import *
import pickletools,onnx
from onnxruntime.quantization import quantize_static,QuantType,QuantFormat,CalibrationDataReader,CalibrationMethod
from onnxruntime.quantization.shape_inference import quant_pre_process
import onnxruntime as rt
import os
def norm():
 vals=[arg for op,arg,_ in pickletools.genops((root.parent/'resnet_normalizer.pkl').read_bytes()) if isinstance(arg,bytes) and len(arg)==8192]
 a,b=[np.frombuffer(z,dtype='<f4') for z in vals]
 assert np.allclose(np.where(a==0,1.,a),b) and (b>0).all()
 return torch.from_numpy(b.copy())
class Deployment(nn.Module):
 def __init__(self,vals):
  super().__init__()
  self.model=Extractor(vals).model
  self.register_buffer('mean',torch.tensor([103.939,116.779,123.68]))
  self.register_buffer('scale',norm())
 def forward(self,rgb):
  x=(rgb.float()-self.mean).permute(0,3,1,2)
  return self.model(x).mean((-1,-2))/self.scale
def calibration():
 root0=P(os.environ['MATCHFRAME_CALIBRATION_DIR'])
 for path in [root0/'match1.mp4',root0/'match2.mp4']:
  for ix,b in enumerate(batches(path,8,rgb=True)):
   if ix%2==0 and len(b)==8:yield b
class Reader(CalibrationDataReader):
 def __init__(self):self.rewind()
 def rewind(self):self.iterator=iter(calibration())
 def get_next(self):
  b=next(self.iterator,None)
  return None if b is None else {'rgb':b}
if __name__=='__main__':
 torch.set_num_threads(5)
 tick=time.perf_counter()
 if not P('spivak-resnet152.float.onnx').is_file():
  with np.load('resnet152-keras.npz',allow_pickle=False) as vals:
   m=Deployment(vals).eval()
  a=torch.zeros((8,224,224,3),dtype=torch.uint8)
  with torch.no_grad():torch.onnx.export(m,(a,),'spivak-resnet152.raw.onnx',input_names=['rgb'],output_names=['features'],opset_version=17,dynamo=False,do_constant_folding=True)
  print('float export',time.perf_counter()-tick,flush=True)
  quant_pre_process('spivak-resnet152.raw.onnx','spivak-resnet152.float.onnx',skip_symbolic_shape=True)
  print('preprocess',time.perf_counter()-tick,flush=True)
  del m
 quantize_static('spivak-resnet152.float.onnx','spivak-resnet152.uint8.onnx',Reader(),quant_format=QuantFormat.QDQ,
   op_types_to_quantize=['Conv','Add','Relu','MaxPool'],per_channel=True,activation_type=QuantType.QUInt8,
   weight_type=QuantType.QInt8,calibrate_method=CalibrationMethod.MinMax,extra_options={'ActivationSymmetric':False,'WeightSymmetric':True})
 onnx.checker.check_model('spivak-resnet152.uint8.onnx')
 print('quantized',P('spivak-resnet152.uint8.onnx').stat().st_size,time.perf_counter()-tick)
