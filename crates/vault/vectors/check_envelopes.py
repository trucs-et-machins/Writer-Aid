import hashlib, struct
from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305

def rotl(v, n): return ((v << n) & 0xffffffff) | (v >> (32 - n))
def qr(s, a, b, c, d):
    s[a] = (s[a] + s[b]) & 0xffffffff; s[d] ^= s[a]; s[d] = rotl(s[d], 16)
    s[c] = (s[c] + s[d]) & 0xffffffff; s[b] ^= s[c]; s[b] = rotl(s[b], 12)
    s[a] = (s[a] + s[b]) & 0xffffffff; s[d] ^= s[a]; s[d] = rotl(s[d], 8)
    s[c] = (s[c] + s[d]) & 0xffffffff; s[b] ^= s[c]; s[b] = rotl(s[b], 7)
def hchacha20(key, nonce16):
    s = [0x61707865, 0x3320646e, 0x79622d32, 0x6b206574] + list(struct.unpack('<8I', key)) + list(struct.unpack('<4I', nonce16))
    for _ in range(10):
        qr(s,0,4,8,12); qr(s,1,5,9,13); qr(s,2,6,10,14); qr(s,3,7,11,15)
        qr(s,0,5,10,15); qr(s,1,6,11,12); qr(s,2,7,8,13); qr(s,3,4,9,14)
    return struct.pack('<8I', *(s[0:4] + s[12:16]))

def xseal(key, nonce24, aad, plain):
    sub = hchacha20(key, nonce24[:16])
    ct = ChaCha20Poly1305(sub).encrypt(b'\x00'*4 + nonce24[16:], plain, aad)
    return ct[:-16], ct[-16:]

def envelope(key, kind, vault, obj, nonce, payload):
    length = struct.pack('<I', len(payload))
    padded = 4096 if 4 + len(payload) <= 4096 else None
    assert padded, "payloads here fit in 4096"
    plain = length + payload + b'\x00' * (4096 - 4 - len(payload))
    header = b'WAV2' + bytes([kind]) + vault + obj + nonce
    body, tag = xseal(key, nonce, header, plain)
    return header, body, tag

if __name__ == '__main__':
    key = bytes.fromhex("6af2d1d4a2db75445d22172564f38ba66693215b935ebc48c6dd7f3ee7e6ddde")
    vault = b'\xaa'*16
    payload = b"Call me Ishmael."
    # check against the existing page vector
    h, body, tag = envelope(key, 1, vault, b'\xbb'*16, b'\x33'*24, payload)
    env = h + body + tag
    print("page len", len(env), "tag", tag.hex(), "sha", hashlib.sha256(env).hexdigest())
    for name, kind, obj, nonce in [("attachment", 7, b'\xcc'*16, b'\x44'*24), ("blob", 8, b'\xdd'*16, b'\x44'*24)]:
        h, body, tag = envelope(key, kind, vault, obj, nonce, payload)
        env = h + body + tag
        print(name, "len", len(env), "header", h.hex(), "tag", tag.hex(), "sha", hashlib.sha256(env).hexdigest())
