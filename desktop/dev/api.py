"""Chama a ponte de desenvolvimento: api.py op '{"json":...}'"""
import json, sys, urllib.request
corpo = json.dumps({"op": sys.argv[1], "p": json.loads(sys.argv[2] if len(sys.argv) > 2 else "{}")}).encode()
r = urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:4178/api", corpo, {"Content-Type": "application/json"}))
print(r.read().decode())
