"""Portal de mentira para tests/windows.rs: exige certificado e entrega uma nota fictícia.

Uso: servidor.py PASTA_DOS_CERTIFICADOS
"""

import base64
import gzip
import http.server
import json
import pathlib
import socketserver
import ssl
import sys

certificados = pathlib.Path(sys.argv[1])
nota = pathlib.Path(__file__).parent.parent / "exemplos" / "nota.xml"


class Portal(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        titular = dict(par[0] for par in self.connection.getpeercert()["subject"])
        esperado = "/contribuintes/DFe/{}?lote=true&cnpjConsulta=99999001000100"
        if titular["commonName"] != "PADARIA MODELO LTDA:99999001000100":
            status, corpo = 403, {}
        elif self.path == esperado.format(1):
            xml = base64.b64encode(gzip.compress(nota.read_bytes())).decode()
            documento = {"NSU": 1, "TipoDocumento": "NFSE", "ArquivoXml": xml}
            status, corpo = 200, {"LoteDFe": [documento]}
        elif self.path == esperado.format(2):
            status, corpo = 404, {"Erros": [{"Codigo": "E2220"}]}
        else:
            status, corpo = 503, {}
        dados = json.dumps(corpo).encode()
        self.send_response(status)
        if status == 503:
            self.send_header("Retry-After", "7")
        self.send_header("Content-Length", str(len(dados)))
        self.end_headers()
        self.wfile.write(dados)


class Servidor(http.server.ThreadingHTTPServer):
    def server_bind(self):
        # O padrão consulta o DNS antes de aceitar conexões, e a consulta pode demorar.
        socketserver.TCPServer.server_bind(self)
        self.server_name, self.server_port = self.server_address


contexto = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
contexto.load_cert_chain(certificados / "servidor.crt", certificados / "servidor.key")
contexto.load_verify_locations(certificados / "autoridade.crt")
contexto.verify_mode = ssl.CERT_REQUIRED
servidor = Servidor(("127.0.0.1", 8443), Portal)
servidor.socket = contexto.wrap_socket(servidor.socket, server_side=True)
servidor.serve_forever()
