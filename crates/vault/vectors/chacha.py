"""ChaCha20, Poly1305 and their AEADs (RFC 8439, draft-irtf-cfrg-xchacha). For checks only."""

import hmac
import struct

_SIGMA = (0x61707865, 0x3320646E, 0x79622D32, 0x6B206574)
_QUARTERS = ((0, 4, 8, 12), (1, 5, 9, 13), (2, 6, 10, 14), (3, 7, 11, 15),
             (0, 5, 10, 15), (1, 6, 11, 12), (2, 7, 8, 13), (3, 4, 9, 14))


def _rounds(state):
    """The 20 rounds over a copy of the state."""
    x = list(state)
    for _ in range(10):
        for a, b, c, d in _QUARTERS:
            for target, left, other, bits in ((a, b, d, 16), (c, d, b, 12),
                                              (a, b, d, 8), (c, d, b, 7)):
                x[target] = (x[target] + x[left]) & 0xFFFFFFFF
                mixed = x[other] ^ x[target]
                x[other] = ((mixed << bits) | (mixed >> (32 - bits))) & 0xFFFFFFFF
    return x


def block(key, counter, nonce):
    """One 64-byte ChaCha20 block, 12-byte nonce."""
    state = _SIGMA + struct.unpack("<8L", key) + (counter,) + struct.unpack("<3L", nonce)
    mixed = _rounds(state)
    return struct.pack("<16L", *[(m + s) & 0xFFFFFFFF for m, s in zip(mixed, state)])


def hchacha20(key, nonce):
    """The 32-byte HChaCha20 subkey from a 16-byte nonce."""
    x = _rounds(_SIGMA + struct.unpack("<8L", key) + struct.unpack("<4L", nonce))
    return struct.pack("<8L", *(x[:4] + x[12:]))


def _xor_stream(key, nonce, data):
    """Encrypts or decrypts, starting at block 1."""
    blocks = (len(data) + 63) // 64
    stream = b"".join(block(key, i + 1, nonce) for i in range(blocks))[: len(data)]
    mixed = int.from_bytes(data, "little") ^ int.from_bytes(stream, "little")
    return mixed.to_bytes(len(data), "little")


def poly1305(key, message):
    """The 16-byte one-time authenticator."""
    r = int.from_bytes(key[:16], "little") & 0x0FFFFFFC0FFFFFFC0FFFFFFC0FFFFFFF
    s = int.from_bytes(key[16:32], "little")
    total = 0
    for start in range(0, len(message), 16):
        chunk = message[start : start + 16] + b"\x01"
        total = (total + int.from_bytes(chunk, "little")) * r % ((1 << 130) - 5)
    return ((total + s) & ((1 << 128) - 1)).to_bytes(16, "little")


def _tag(key, nonce, aad, ciphertext):
    """The AEAD tag of RFC 8439 section 2.8."""
    message = b"".join(part + bytes(-len(part) % 16) for part in (aad, ciphertext))
    message += struct.pack("<QQ", len(aad), len(ciphertext))
    return poly1305(block(key, 0, nonce)[:32], message)


def _split(key, nonce):
    """The XChaCha20 subkey and 12-byte nonce for a 24-byte nonce."""
    return hchacha20(key, nonce[:16]), bytes(4) + nonce[16:]


def seal12(key, nonce, plaintext, aad):
    """ChaCha20-Poly1305: ciphertext followed by the tag."""
    ciphertext = _xor_stream(key, nonce, plaintext)
    return ciphertext + _tag(key, nonce, aad, ciphertext)


def seal(key, nonce, plaintext, aad):
    """XChaCha20-Poly1305: ciphertext followed by the tag."""
    subkey, short = _split(key, nonce)
    return seal12(subkey, short, plaintext, aad)


def open_sealed(key, nonce, sealed, aad):
    """XChaCha20-Poly1305 open; None when the tag does not fit."""
    subkey, short = _split(key, nonce)
    ciphertext, tag = sealed[:-16], sealed[-16:]
    if len(sealed) < 16 or not hmac.compare_digest(tag, _tag(subkey, short, aad, ciphertext)):
        return None
    return _xor_stream(subkey, short, ciphertext)
