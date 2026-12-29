"""Assemble notices from the locked build graph and model assets."""
from pathlib import Path
import subprocess,sys,json
root=Path(__file__).resolve().parent.parent
target=sys.argv[2] if len(sys.argv)>2 else "x86_64-pc-windows-msvc"
packages=json.loads(subprocess.check_output(["cargo","metadata","--format-version","1","--locked","--offline","--filter-platform",target],cwd=root))["packages"]
out=[(root/"NOTICE").read_text(encoding="utf-8").strip(), (root/"LICENSE").read_text(encoding="utf-8-sig").strip(), "MatchFrame / Windows x64\n\nRF-DETR Nano and Medium / Roboflow and ONNX Community / Apache-2.0\nhttps://github.com/roboflow/rf-detr\nhttps://huggingface.co/onnx-community/rfdetr_nano-ONNX/blob/main/onnx/model_uint8.onnx\nhttps://huggingface.co/onnx-community/rfdetr_medium-ONNX/blob/main/onnx/model_uint8.onnx\n\nONNX Runtime 1.20.1 / Microsoft / MIT\nhttps://github.com/microsoft/onnxruntime/releases/tag/v1.20.1"]
if target == "aarch64-apple-darwin":
    out[-1]=out[-1].replace("Windows x64", "macOS arm64")
out.append("MatchFrame local action spotting / models/spivak-resnet152.uint8.onnx and models/spivak-heads.onnx\n"
           "Model notices: models/SPIVAK-NOTICES.txt\n"
           "License text: models/CC-BY-4.0.txt / Apache-2.0")
for name in ["SPIVAK-NOTICES.txt","CC-BY-4.0.txt","ORT-LICENSE.txt","ORT-NOTICES.txt"]:
    out.append((root/"models"/name).read_text(encoding="utf-8-sig",errors="replace"))
licenses={}
for pkg in sorted(packages,key=lambda x:x["name"]):
    if not pkg["source"]:continue
    label=pkg["name"]+" "+pkg["version"]
    out.append("{} | {} | {}".format(label,pkg["license"],pkg["repository"] or "https://crates.io/crates/"+pkg["name"]))
    files=Path(pkg["manifest_path"]).parent.iterdir()
    for file in files:
        if file.is_file() and file.name.lower().startswith(("license","notice","copyright","copying","unlicense")):
            text=file.read_text(encoding="utf-8-sig",errors="replace").strip()
            licenses.setdefault(text,[]).append(label)
for text,names in licenses.items():out.append(", ".join(names)+"\n\n"+text)
Path(sys.argv[1]).write_text("\n\n".join(out),encoding="utf8")
