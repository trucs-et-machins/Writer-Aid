"""Argon2id version 19 (RFC 9106) and HKDF-SHA256 (RFC 5869). For checks only."""

import hashlib
import hmac
import struct

_MASK = 0xFFFFFFFFFFFFFFFF


def _le32(value):
    """Four bytes, little-endian."""
    return struct.pack("<L", value)


def _long_hash(data, length):
    """The variable-length hash H' of section 3.3."""
    data = _le32(length) + data
    if length <= 64:
        return hashlib.blake2b(data, digest_size=length).digest()
    part = hashlib.blake2b(data).digest()
    out = part[:32]
    while length - len(out) > 64:
        part = hashlib.blake2b(part).digest()
        out += part[:32]
    return out + hashlib.blake2b(part, digest_size=length - len(out)).digest()


def _mix(v, a, b, c, d):
    """GB: the BlaMka quarter round of section 3.6."""
    for x, y, z, bits in ((a, b, d, 32), (c, d, b, 24), (a, b, d, 16), (c, d, b, 63)):
        v[x] = (v[x] + v[y] + 2 * (v[x] & 0xFFFFFFFF) * (v[y] & 0xFFFFFFFF)) & _MASK
        mixed = v[z] ^ v[x]
        v[z] = ((mixed >> bits) | (mixed << (64 - bits))) & _MASK


def _permute(q, index):
    """The permutation P on the 16 words named by `index`."""
    v = [q[i] for i in index]
    for a, b, c, d in ((0, 4, 8, 12), (1, 5, 9, 13), (2, 6, 10, 14), (3, 7, 11, 15),
                       (0, 5, 10, 15), (1, 6, 11, 12), (2, 7, 8, 13), (3, 4, 9, 14)):
        _mix(v, a, b, c, d)
    for i, value in zip(index, v):
        q[i] = value


_ROWS = [range(16 * i, 16 * i + 16) for i in range(8)]
_COLUMNS = [[16 * r + 2 * i + k for r in range(8) for k in (0, 1)] for i in range(8)]


def _compress(x, y):
    """The compression function G of section 3.5."""
    r = [a ^ b for a, b in zip(x, y)]
    q = list(r)
    for index in _ROWS + _COLUMNS:
        _permute(q, index)
    return [a ^ b for a, b in zip(q, r)]


def _references(memory, params, position):
    """The pseudo-random J1 J2 words of one segment (section 3.4.1)."""
    passes, lane, piece = position
    total, iterations, segment = params
    if passes == 0 and piece < 2:
        head = [passes, lane, piece, total, iterations, 2]
        words = []
        for counter in range(1, segment // 128 + 2):
            block = head + [counter] + [0] * 121
            words += _compress([0] * 128, _compress([0] * 128, block))
        return words
    return None


def _fill_segment(memory, params, position):
    """Fills one segment of one lane."""
    passes, lane, piece = position
    total, _, segment = params
    lanes, length = len(memory), 4 * segment
    pseudo = _references(memory, params, position)
    for i in range(2 if passes == 0 and piece == 0 else 0, segment):
        column = piece * segment + i
        previous = memory[lane][(column - 1) % length]
        word = pseudo[i] if pseudo else previous[0]
        other = lane if passes == 0 and piece == 0 else (word >> 32) % lanes
        done = piece * segment if passes == 0 else length - segment
        if other == lane:
            area = done + i - 1
        else:
            area = done - (1 if i == 0 else 0)
        x = ((word & 0xFFFFFFFF) ** 2) >> 32
        start = 0 if passes == 0 else ((piece + 1) % 4) * segment
        ref = (start + area - 1 - ((area * x) >> 32)) % length
        new = _compress(previous, memory[other][ref])
        if passes:
            new = [a ^ b for a, b in zip(new, memory[lane][column])]
        memory[lane][column] = new


def argon2id(password, salt, memory_kib, iterations, lanes, length=32, secret=b"", data=b""):
    """The Argon2id tag (RFC 9106 section 3)."""
    seed = b"".join(_le32(v) for v in (lanes, length, memory_kib, iterations, 19, 2))
    for part in (password, salt, secret, data):
        seed += _le32(len(part)) + part
    h0 = hashlib.blake2b(seed).digest()
    segment = memory_kib // (4 * lanes)
    memory = [[None] * (4 * segment) for _ in range(lanes)]
    for lane in range(lanes):
        for column in (0, 1):
            raw = _long_hash(h0 + _le32(column) + _le32(lane), 1024)
            memory[lane][column] = list(struct.unpack("<128Q", raw))
    params = (4 * segment * lanes, iterations, segment)
    for passes in range(iterations):
        for piece in range(4):
            for lane in range(lanes):
                _fill_segment(memory, params, (passes, lane, piece))
    final = memory[0][-1]
    for lane in memory[1:]:
        final = [a ^ b for a, b in zip(final, lane[-1])]
    return _long_hash(struct.pack("<128Q", *final), length)


def hkdf(ikm, salt, info, length=32):
    """HKDF-SHA256, extract then expand."""
    prk = hmac.new(salt, ikm, hashlib.sha256).digest()
    out, block, counter = b"", b"", 1
    while len(out) < length:
        block = hmac.new(prk, block + info + bytes([counter]), hashlib.sha256).digest()
        out, counter = out + block, counter + 1
    return out[:length]
