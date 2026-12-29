# Contêiner do fatiador: o PrusaSlicer do Debian, só para testar o que o motor exporta.
# Programa à parte, como o Blender: não entra no motor nem na versão publicada.
# É a imagem oficial do Debian, pela cópia que o próprio Docker mantém fora do Docker Hub.
FROM public.ecr.aws/docker/library/debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979

RUN apt-get update \
 && apt-get install -y --no-install-recommends prusa-slicer python3-minimal python3-coverage \
 && rm -rf /var/lib/apt/lists/*

ENV HOME=/tmp PYTHONDONTWRITEBYTECODE=1 LC_ALL=C.UTF-8
WORKDIR /projeto
