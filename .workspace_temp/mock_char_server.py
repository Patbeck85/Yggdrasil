#!/usr/bin/env python3
"""Minimaler Mock-Char-Server für den NPC-E2E-Test.
Antwortet auf die Map-Server Inter-Server-Auth (0x2712) mit ACK (0x1227).
"""

import socket
import threading
import sys

INTER_AUTH_PACKET_ID = 0x2712
INTER_AUTH_ACK = bytes([0x12, 0x27])

def handle_client(conn, addr):
    print(f"[MockChar] Client connected from {addr}", flush=True)
    try:
        # Puffer für eingehende Daten
        buf = b""
        while True:
            data = conn.recv(4096)
            if not data:
                break
            buf += data
            print(f"[MockChar] Received {len(data)} bytes: {buf.hex()}", flush=True)
            
            # Prüfe ob wir ein完整es Auth-Paket haben
            if len(buf) >= 4:
                packet_id = int.from_bytes(buf[0:2], 'little')
                total_len = int.from_bytes(buf[2:4], 'little')
                
                if packet_id == INTER_AUTH_PACKET_ID and len(buf) >= total_len:
                    # Sende ACK
                    conn.sendall(INTER_AUTH_ACK)
                    print(f"[MockChar] Sent INTER_AUTH_ACK: {INTER_AUTH_ACK.hex()}", flush=True)
                    
                    # Rest des Puffers nach Auth-Paket
                    buf = buf[total_len:]
                    
                    # Prüfe auf GetMapName (0x2afa)
                    if len(buf) >= 4:
                        packet_id2 = int.from_bytes(buf[0:2], 'little')
                        total_len2 = int.from_bytes(buf[2:4], 'little')
                        if packet_id2 == 0x2afa and len(buf) >= total_len2:
                            print(f"[MockChar] Received GetMapName (0x2afa), len={total_len2}", flush=True)
                            buf = buf[total_len2:]
                    
                    # Warte auf Shutdown (offen halten)
                    while True:
                        data = conn.recv(4096)
                        if not data:
                            break
    except Exception as e:
        print(f"[MockChar] Error: {e}", flush=True)
    finally:
        conn.close()
        print(f"[MockChar] Client disconnected from {addr}", flush=True)

def main():
    server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    server.bind(('127.0.0.1', 6122))
    server.listen(5)
    print("[MockChar] Listening on 127.0.0.1:6122", flush=True)
    
    try:
        while True:
            conn, addr = server.accept()
            t = threading.Thread(target=handle_client, args=(conn, addr), daemon=True)
            t.start()
    except KeyboardInterrupt:
        pass
    finally:
        server.close()

if __name__ == "__main__":
    main()