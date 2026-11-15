#!/usr/bin/env python3
"""A fake ESC/POS network printer for test_printing.sh.

Listens on the printer port (default 9100, the config's
printer_port; both configured printer hosts are 127.0.0.1
in dev, so one listener receives the kitchen and counter
targets alike). Every accepted connection's payload is
written to its own file in the capture directory as
conn_<seq>.bin, with a matching conn_<seq>.txt holding the
payload decoded as Shift_JIS (the renderer's encoding) for
content assertions. A suite snapshots the directory before
its actions and only reads records newer than its snapshot.

Usage: fake_printer.py <capture_dir> [port]
"""

import os
import socket
import sys
import threading

capture_dir = sys.argv[1]
port = int(sys.argv[2]) if len(sys.argv) > 2 else 9100
os.makedirs(capture_dir, exist_ok=True)

_counter = [0]
_lock = threading.Lock()


def handle(conn):
    chunks = []
    while True:
        try:
            data = conn.recv(65536)
        except OSError:
            break
        if not data:
            break
        chunks.append(data)
    conn.close()
    payload = b"".join(chunks)
    if not payload:
        return
    with _lock:
        _counter[0] += 1
        seq = _counter[0]
    with open(os.path.join(capture_dir, f"conn_{seq:04d}.bin"), "wb") as f:
        f.write(payload)
    with open(os.path.join(capture_dir, f"conn_{seq:04d}.txt"), "w", encoding="utf-8") as f:
        f.write(payload.decode("shift_jis", errors="replace"))


server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
server.bind(("127.0.0.1", port))
server.listen(16)
while True:
    conn, _ = server.accept()
    threading.Thread(target=handle, args=(conn,), daemon=True).start()
