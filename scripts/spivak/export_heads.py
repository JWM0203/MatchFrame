import time
from pathlib import Path as P
import tensorflow as tf

root=P(__file__).resolve().parent.parent
tf.config.optimizer.set_experimental_options({'remapping':False})
import tf2onnx, onnx, collections
tic=time.perf_counter()
keep=[tf.saved_model.load(str(root/n)) for n in ['conf','delta']]
conf,delta=[m.signatures['serving_default'] for m in keep]
spec=[tf.TensorSpec([224,2048],tf.float32,name='features')]
@tf.function(input_signature=spec)
def heads(features):
    x=features[None,:,:,None]
    a=tf.math.sigmoid(conf(main_input=x)['confidence_logits'][0,:,:,0])
    b=delta(main_input=x)['delta'][0,:,:,0]*12.0
    return tf.identity(a,name='confidence'), tf.identity(b,name='delta')
g,_=tf2onnx.convert.from_function(heads,input_signature=spec,opset=17)
for out,name in zip(g.graph.output,['confidence','delta']):
    old=out.name
    for node in g.graph.node:
        for io in (node.input,node.output):
            for j,x in enumerate(io):
                if x==old:io[j]=name
    out.name=name
onnx.checker.check_model(g)
onnx.save(g,'spivak-heads.float.onnx')
print(time.perf_counter()-tic,P('spivak-heads.float.onnx').stat().st_size)
print(collections.Counter(n.op_type for n in g.graph.node))
