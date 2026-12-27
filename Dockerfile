# Contêiner do motor: compila e testa. O código vem montado de fora, não é copiado.
FROM rust:1.100.1-slim-bookworm@sha256:47145dcd375f5f2a29b245a79009b5a341c6001cf42e9bff5f5e5ab9f4abf16a

RUN rustup component add rustfmt clippy \
 && apt-get update \
 && apt-get install -y --no-install-recommends g++ make cmake git python3 curl ca-certificates \
 && rm -rf /var/lib/apt/lists/*

ARG DENY=0.22.3
ARG DENY_SHA=f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c
RUN f=cargo-deny-${DENY}-x86_64-unknown-linux-musl \
 && curl -fsSL -o /tmp/deny.tgz https://github.com/EmbarkStudios/cargo-deny/releases/download/${DENY}/$f.tar.gz \
 && echo "${DENY_SHA}  /tmp/deny.tgz" | sha256sum -c - \
 && tar -xzf /tmp/deny.tgz -C /tmp && install -m 755 /tmp/$f/cargo-deny /usr/local/bin/cargo-deny \
 && rm -rf /tmp/deny.tgz /tmp/$f

# Mede quanto do código os testes unitários percorrem.
ARG COV=0.9.4
ARG COV_SHA=bbb821cd0a04d712d80a667724b86139373fdf534e51cdbf158ece6d90613267
RUN rustup component add llvm-tools \
 && curl -fsSL -o /tmp/cov.tgz https://github.com/taiki-e/cargo-llvm-cov/releases/download/v${COV}/cargo-llvm-cov-x86_64-unknown-linux-musl.tar.gz \
 && echo "${COV_SHA}  /tmp/cov.tgz" | sha256sum -c - \
 && tar -xzf /tmp/cov.tgz -C /usr/local/bin cargo-llvm-cov && rm /tmp/cov.tgz

# A conta de sólidos (unir, furar, cortar) é do Manifold, em C++. Ele fica pronto na
# imagem: senão, a biblioteca do Rust baixaria e compilaria tudo de novo a cada limpeza.
# A versão é a que o `manifold3d` do Cargo.lock pede. Um núcleo só: mesma saída sempre.
ARG MANIFOLD=v4.0.0
ARG MANIFOLD_SHA=2800e3b453e4c16b4c28530d8cdaa6451d423369
RUN git -c advice.detachedHead=false clone -q --depth 1 --branch ${MANIFOLD} https://github.com/elalish/manifold.git /tmp/manifold \
 && [ "$(git -C /tmp/manifold rev-parse HEAD)" = "${MANIFOLD_SHA}" ] \
 && cmake -S /tmp/manifold -B /tmp/manifold/feito -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF \
      -DCMAKE_POSITION_INDEPENDENT_CODE=ON -DMANIFOLD_CBIND=ON -DMANIFOLD_PAR=OFF -DMANIFOLD_TEST=OFF \
      -DMANIFOLD_PYBIND=OFF -DMANIFOLD_JSBIND=OFF \
 && cmake --build /tmp/manifold/feito --parallel 3 \
 && mkdir -p /opt/manifold && find /tmp/manifold/feito -name 'libmanifold*.a' -exec cp {} /opt/manifold/ \; \
 && ls /opt/manifold/libmanifold.a /opt/manifold/libmanifoldc.a && rm -rf /tmp/manifold
ENV MANIFOLD3D_LIB_DIR=/opt/manifold MANIFOLD3D_LIB_KIND=static

# O volume do cache herda esta permissão, então qualquer usuário da máquina consegue gravar.
RUN mkdir -p /cache && chmod 1777 /cache
ENV CARGO_HOME=/cache/cargo CARGO_TARGET_DIR=/cache/target CARGO_TERM_COLOR=never HOME=/tmp
WORKDIR /projeto
