# Contêiner do conversor: Blender como biblioteca (bpy). Fica fora do motor.
FROM python:3.13-slim-bookworm@sha256:e7eb637a371cde6969075753238611dfda78dc9eeea4b5790708ebf4f1addee7

RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      libx11-6 libxi6 libxxf86vm1 libxfixes3 libxrender1 libxkbcommon0 libsm6 libice6 libgl1 libegl1 libgomp1 \
 && rm -rf /var/lib/apt/lists/*

RUN pip install --no-cache-dir bpy==5.3.1

ENV HOME=/tmp PYTHONDONTWRITEBYTECODE=1
WORKDIR /projeto
