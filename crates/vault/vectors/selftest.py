"""Published vectors for the primitives; a wrong primitive stops the check."""

import chacha
from argon2id import argon2id, hkdf

_LADIES = (b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip "
           b"for the future, sunscreen would be it.")
_AAD = bytes.fromhex("50515253c0c1c2c3c4c5c6c7")
_KEY32 = bytes(range(32))
_KEY80 = bytes(range(0x80, 0xA0))


def _cases():
    """(name, computed, published) for every primitive."""
    block = chacha.block(_KEY32, 1, bytes.fromhex("000000090000004a00000000"))
    yield "RFC 8439 2.3.2 block", block.hex(), (
        "10f1e7e4d13b5915500fdd1fa32071c4c7d1f4c733c068030422aa9ac3d46c4e"
        "d2826446079faa0914c2d705d98b02a2b5129cd1de164eb9cbd083e8a2503c4e")
    key = bytes.fromhex("85d6be7857556d337f4452fe42d506a80103808afb0db2fd4abff6af4149f51b")
    mac = chacha.poly1305(key, b"Cryptographic Forum Research Group")
    yield "RFC 8439 2.5.2 Poly1305", mac.hex(), "a8061dc1305136c6c22b8baf0c0127a9"
    aead = chacha.seal12(_KEY80, bytes.fromhex("070000004041424344454647"), _LADIES, _AAD)
    yield "RFC 8439 2.8.2 AEAD", (aead[:16] + aead[-16:]).hex(), (
        "d31a8d34648e60db7b86afbc53ef7ec2" "1ae10b594f09e26a7e902ecbd0600691")
    sub = chacha.hchacha20(_KEY32, bytes.fromhex("000000090000004a0000000031415927"))
    yield "XChaCha draft 2.2.1 HChaCha20", sub.hex(), (
        "82413b4227b27bfed30e42508a877d73a0f9e4d58a74a853c12ec41326d3ecdc")
    nonce = bytes(range(0x40, 0x58))
    sealed = chacha.seal(_KEY80, nonce, _LADIES, _AAD)
    yield "XChaCha draft A.3.1 AEAD", (sealed[:16] + sealed[-16:]).hex(), (
        "bd6d179d3e83d43b9576579493c0e939" "c0875924c1c7987947deafd8780acf49")
    yield "XChaCha open", chacha.open_sealed(_KEY80, nonce, sealed, _AAD), _LADIES
    tag = argon2id(b"\x01" * 32, b"\x02" * 16, 32, 3, 4, 32, b"\x03" * 8, b"\x04" * 12)
    yield "RFC 9106 5.3 Argon2id", tag.hex(), (
        "0d640df58d78766c08c037a34a8b53c9d01ef0452d75b65eb52520e96b01e659")
    okm = hkdf(b"\x0b" * 22, bytes(range(13)), bytes(range(0xF0, 0xFA)), 42)
    yield "RFC 5869 A.1 HKDF", okm.hex(), (
        "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf"
        "34007208d5b887185865")


def run():
    """Runs every case, returning how many passed."""
    count = 0
    for name, got, expected in _cases():
        if got != expected:
            raise SystemExit(f"self-test failed: {name}: {got}")
        count += 1
    return count
