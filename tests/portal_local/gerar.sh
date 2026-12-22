#!/usr/bin/env bash
# Cria, numa pasta temporária, os certificados fictícios do teste em tests/windows.rs.
# Uso: gerar.sh PASTA. Nada do que sai daqui entra no repositório.
set -euo pipefail
cd "$1"

cat > autoridade.cnf <<'FIM'
[req]
distinguished_name = nome
x509_extensions = ext
prompt = no
[nome]
CN = Autoridade Ficticia de Teste
[ext]
basicConstraints = critical,CA:true
keyUsage = critical,keyCertSign,cRLSign
FIM
openssl req -x509 -newkey rsa:2048 -nodes -days 400 -config autoridade.cnf \
  -keyout autoridade.key -out autoridade.crt

emitir() { # nome, dias
  openssl req -new -newkey rsa:2048 -nodes -config "$1.cnf" -keyout "$1.key" -out "$1.csr"
  openssl x509 -req -in "$1.csr" -CA autoridade.crt -CAkey autoridade.key -CAcreateserial \
    -days "$2" -extfile "$1.cnf" -extensions ext -out "$1.crt"
}

cat > servidor.cnf <<'FIM'
[req]
distinguished_name = nome
prompt = no
[nome]
CN = localhost
[ext]
subjectAltName = DNS:localhost
extendedKeyUsage = serverAuth
FIM
emitir servidor 200

cat > empresa.cnf <<'FIM'
[req]
distinguished_name = nome
prompt = no
[nome]
CN = PADARIA MODELO LTDA:99999001000100
[ext]
subjectAltName = otherName:2.16.76.1.3.3;PRINTABLESTRING:99999001000100
extendedKeyUsage = clientAuth
FIM
emitir empresa 200

openssl pkcs12 -export -inkey empresa.key -in empresa.crt -certfile autoridade.crt \
  -certpbe PBE-SHA1-3DES -keypbe PBE-SHA1-3DES -macalg sha1 \
  -passout pass:teste -out empresa.pfx
