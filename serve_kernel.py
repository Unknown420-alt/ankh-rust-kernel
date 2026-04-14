#!/usr/bin/env python3
"""Start HTTP server to serve kernel for iPXE network boot"""

import http.server
import socketserver
import os

PORT = 8080

class Handler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, format, *args):
        # Suppress logging
        pass

os.chdir('E:/kerneltest1/target')
print(f"Serving kernel at http://localhost:{PORT}/ankh.iso")
print("In QEMU, press Ctrl-B to get to iPXE prompt, then:")
print(f"  dhcp")
print(f"  kernel http://10.0.2.2:{PORT}/ankh.iso")
print("Or use:")
print(f"  chainloader http://10.0.2.2:{PORT}/ankh.iso")

with socketserver.TCPServer(("", PORT), Handler) as httpd:
    httpd.serve_forever()
