import onnx
from onnx import numpy_helper as npy,helper
import numpy as np,collections
from pathlib import Path
m=onnx.load('spivak-heads.float.onnx')
weights={w.name:w for w in m.graph.initializer}
for n in m.graph.node:
 if n.op_type not in ('Conv','ConvTranspose'):continue
 original=n.input[1]
 if original not in weights:continue
 tensor=weights.pop(original);w=npy.to_array(tensor)
 axis=1 if n.op_type=='ConvTranspose' else 0
 scale=np.maximum(np.abs(w).max(axis=tuple(i for i in range(w.ndim) if i!=axis))/127.,1e-9).astype('float32')
 q=np.rint(w/scale.reshape([len(scale) if i==axis else 1 for i in range(w.ndim)])).clip(-127,127).astype(np.int8)
 m.graph.initializer.remove(tensor)
 for name,a in [('int8',q),('scale',scale),('zero',np.zeros(len(scale),np.int8))]:
  m.graph.initializer.append(npy.from_array(a,original+'_'+name))
deqs=[]
names={w.name for w in m.graph.initializer}
for name in sorted(names):
 if name.endswith('_int8'):
  key=name[:-5]
  node=next(n for n in m.graph.node if len(n.input)>1 and n.input[1]==key)
  axis=1 if node.op_type=='ConvTranspose' else 0
  deqs.append(helper.make_node('DequantizeLinear',[name,key+'_scale',key+'_zero'],[key],axis=axis))
for n in reversed(deqs):m.graph.node.insert(0,n)
onnx.checker.check_model(m)
onnx.save(m,'spivak-heads.onnx')
print('weights',len(deqs),Path('spivak-heads.onnx').stat().st_size)

