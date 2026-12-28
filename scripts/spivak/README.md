# Event model conversion

The Windows runtime loads preconverted ONNX graphs. For a working checkout use [the restore script](../get-models.ps1). These optional development scripts document the conversion process. Calibration varies with the source clips. Rebuilt models can differ from the release checksums and require separate validation.

## Source inputs

Use a fresh, disposable copy of this directory. Place the inputs in its parent directory and verify them before loading. The table lists the files and SHA-256 digests used for the reference conversion. Download Yahoo's confidence and offset SavedModels and normalization data from [the pinned Spivak revision](https://huggingface.co/yahoo-inc/spivak-action-spotting-soccernet/tree/1dced1b7a921f95ab741cad59325ee2e4dc08496). Use [Keras ResNet152 weights without the classifier](https://storage.googleapis.com/tensorflow/keras-applications/resnet/resnet152_weights_tf_dim_ordering_tf_kernels_notop.h5) for the image encoder. See [credits and modifications](../../models/SPIVAK-NOTICES.txt) and [third-party terms](../../THIRD-PARTY.md).

| Local path | SHA-256 |
|---|---|
| resnet152.h5 | a4cdce05b519d72205245c6f7ffd368180c7065d46c7a6bfc27902f0278c828a |
| resnet_normalizer.pkl | e949c0f41c5e7cc535c39b7f76264aa36caa54918bb65584d85ea444a96ab1cc |
| conf/saved_model.pb | 9bfe328be674a6fe647c72fb2dad69b44193ebcec5d1077d854f65c3d0ccfcac |
| conf/variables/variables.index | 5d0530dbda569f2bc62a9272ef265d12434347f672f2e35402d9d784a818a5f6 |
| conf/variables/variables.data-00000-of-00001 | f0fca9c8e3788922ad99696f0ea82ae4203f70b3fe4abdfea769210e8b1b4678 |
| delta/saved_model.pb | e4439c755fbe6e09b54d8e8d9496f03ae1275a52ef6b08ba65ebbd90b7207e15 |
| delta/variables/variables.index | a733c877c44a4f92f711fc648b7fb7432d8add9ded18deeb3e00722dceb80d74 |
| delta/variables/variables.data-00000-of-00001 | bd5da8c10568e8bab07c2b3a34b0e01963f2d3163a7aab720fc781e271928f43 |

Map the upstream Yahoo files to the local inputs as follows.

- `models/spotting_test_resnet_normalized_confidence_zoo_lr1e-3_dwd2e-4_sr0.5_mu2.0/best_model/` → `../conf/`.
- `models/spotting_test_resnet_normalized_delta_zoo_lr1e-3_dwd5e-4_sr0.5/best_model/` → `../delta/`.
- `models/resnet_normalizer.pkl` → `../resnet_normalizer.pkl`. The scripts read the two scale arrays with `pickletools` and check the float32 values.

## Conversion order

Run from the directory containing these scripts. The reference conversion used separate Python environments. The TensorFlow steps used TensorFlow 2.15.1, tf2onnx 1.16.1 and ONNX 1.16.1. The export and quantization steps used PyTorch 2.10.0, ONNX 1.20.1, NumPy 2.3.5 and ONNX Runtime 1.24.4. Install FFmpeg on PATH for calibration.

1. Run `keras_export.py` in the TensorFlow environment to write `resnet152-keras.npz`. Optionally point `MATCHFRAME_REFERENCE_CLIP` at a short test video to produce reference feature samples.
2. In the PyTorch environment, set `MATCHFRAME_CALIBRATION_DIR` to a directory containing your own `match1.mp4` and `match2.mp4`. Use at least one complete eight-frame batch per clip at two frames per second. Run `export_resnet.py` to fold batch normalization, include the Yahoo scale and quantize the encoder. This writes `spivak-resnet152.uint8.onnx`.
3. Run `export_heads.py` in the TensorFlow environment to combine confidence and offset prediction into `spivak-heads.float.onnx`.
4. Run `quant_heads.py` in the ONNX 1.20.1 environment to quantize the convolution weights and write `spivak-heads.onnx`. Keep the attribution files with the model outputs.

## Runtime shapes

The feature network consumes RGB uint8 batches of shape `[8, 224, 224, 3]` at two frames per second. Preserve aspect ratio, scale the shorter side to 224 and take the center crop. The graph includes preprocessing and normalization. Its output is a float32 array of shape `[8, 2048]`.

The temporal network takes float32 features of shape `[224, 2048]`. Its `confidence` and `delta` outputs each have shape `[224, 17]`. Sigmoid and the time-offset multiplier are inside the graph. See the [Rust inference code](../../src/spotting/inference.rs) for window handling.
