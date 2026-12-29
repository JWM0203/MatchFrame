"""Sign the exact, final SHA256SUMS.txt bytes on the Windows release workstation.

Requires cryptography and pywin32. The signing seed stays under the publisher's
Windows profile, protected by DPAPI. Never commit or ship the private key.
"""
from argparse import ArgumentParser
from pathlib import Path
import os
import re
import hashlib

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
import win32crypt

public = Path(__file__).resolve().parents[1] / "src/update/public-key.txt"
secret = Path(os.environ["LOCALAPPDATA"]) / "MatchFrame-Release" / "signing-key.dpapi"
context = b"MatchFrame/release/v1\n"

def signing_key(init):
    if init:
        if public.exists() or secret.exists():
            raise SystemExit("A key already exists. Refusing to rotate it.")
        key = Ed25519PrivateKey.generate()
        secret.parent.mkdir(parents=True, exist_ok=True)
        with secret.open("xb") as out:
            out.write(win32crypt.CryptProtectData(key.private_bytes_raw(), "MatchFrame", None, None, None, 1))
        with public.open("x", encoding="ascii", newline="\n") as out:
            out.write(key.public_key().public_bytes_raw().hex() + "\n")
    key = Ed25519PrivateKey.from_private_bytes(win32crypt.CryptUnprotectData(secret.read_bytes(), None, None, None, 1)[1])
    if key.public_key().public_bytes_raw() != bytes.fromhex(public.read_text(encoding="ascii")):
        raise SystemExit("The signing key does not match this checkout.")
    return key

def sign(folder, key):
    manifest = folder / "SHA256SUMS.txt"
    data = manifest.read_bytes()
    if not 0 < len(data) <= 65536:
        raise SystemExit("Invalid manifest size.")
    names = set()
    for line in data.decode("ascii").splitlines():
        row = re.fullmatch(r"([0-9a-f]{64})  ([A-Za-z0-9][A-Za-z0-9_.-]+)", line)
        if not row or row[2] in names:
            raise SystemExit("Invalid or duplicate entry.")
        path = folder / row[2]
        if path.is_symlink() or not path.is_file() or path.parent.resolve() != folder.resolve():
            raise SystemExit("Invalid attachment.")
        with path.open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != row[1]:
                raise SystemExit("Mismatched hash for " + path.name)
        names.add(path.name)
    sig = key.sign(context + data)
    key.public_key().verify(sig, context + data)
    (folder / "SHA256SUMS.txt.sig").write_bytes(sig.hex().encode("ascii") + b"\n")
    print("Verified and signed", len(names), "release attachments.")

if __name__ == "__main__":
    parser = ArgumentParser()
    parser.add_argument("--init", action="store_true", help="bootstrap a new product before shipping any build")
    parser.add_argument("folder", nargs="?", type=Path)
    args = parser.parse_args()
    if not args.init and not args.folder:
        parser.error("pass the directory containing SHA256SUMS.txt and the final assets")
    key = signing_key(args.init)
    if args.folder:
        sign(args.folder, key)
