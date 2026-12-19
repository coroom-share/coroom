# syntax=docker/dockerfile:1

FROM --platform=$BUILDPLATFORM rust:1-bookworm AS build
ARG TARGETARCH
ARG TARGETVARIANT
WORKDIR /src
COPY rust-toolchain.toml ./
RUN case "$TARGETARCH" in \
      amd64) triple=x86_64-unknown-linux-gnu; packages=x86-64-linux-gnu; libc=amd64 ;; \
      arm64) triple=aarch64-unknown-linux-gnu; packages=aarch64-linux-gnu; libc=arm64 ;; \
      arm) [ "${TARGETVARIANT:-v7}" = v7 ] || { echo "arm is supported only as v7: $TARGETVARIANT" >&2; exit 1; }; \
           triple=armv7-unknown-linux-gnueabihf; packages=arm-linux-gnueabihf; libc=armhf ;; \
      *) echo "unsupported architecture: $TARGETARCH" >&2; exit 1 ;; \
    esac \
    && echo "$triple" > /triple \
    && if [ "$(uname -m)" != "${triple%%-*}" ]; then \
         apt-get update \
         && apt-get install -y --no-install-recommends "gcc-$packages" "g++-$packages" "libc6-dev-$libc-cross" \
         && rm -rf /var/lib/apt/lists/*; \
       fi \
    && channel="$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)" \
    && rustup toolchain install "$channel" --profile minimal --no-self-update \
    && rustup target add "$triple" --toolchain "$channel"
ENV CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
    CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc \
    CXX_aarch64_unknown_linux_gnu=aarch64-linux-gnu-g++ \
    AR_aarch64_unknown_linux_gnu=aarch64-linux-gnu-ar \
    CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER=arm-linux-gnueabihf-gcc \
    CC_armv7_unknown_linux_gnueabihf=arm-linux-gnueabihf-gcc \
    CXX_armv7_unknown_linux_gnueabihf=arm-linux-gnueabihf-g++ \
    AR_armv7_unknown_linux_gnueabihf=arm-linux-gnueabihf-ar \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
    CC_x86_64_unknown_linux_gnu=x86_64-linux-gnu-gcc \
    CXX_x86_64_unknown_linux_gnu=x86_64-linux-gnu-g++ \
    AR_x86_64_unknown_linux_gnu=x86_64-linux-gnu-ar
COPY . .
RUN --mount=type=cache,id=coroom-registry-${TARGETARCH},target=/usr/local/cargo/registry \
    --mount=type=cache,id=coroom-target-${TARGETARCH},target=/src/target \
    triple="$(cat /triple)" \
    && cargo build --release --locked -p coroom-server --target "$triple" \
         --message-format=json-render-diagnostics > /tmp/cargo-messages.json \
    && python3 tools/prune-cargo-target.py "target/$triple/release" /tmp/cargo-messages.json \
    && install -D -m 0755 "target/$triple/release/coroom-server" /out/coroom-server \
    && python3 -c 'import os, struct, sys; os.setxattr(sys.argv[1], "security.capability", struct.pack("<5I", 0x02000000, 1 << 12, 0, 0, 0))' /out/coroom-server \
    && install -d -m 0700 /out/data

# coroom-server carries CAP_NET_ADMIN as a permitted file capability (VFS v2 xattr, no effective
# bit): granted only when the container adds it (Compose does) and used just to force the UDP
# socket buffers past net.core.rmem_max/wmem_max. Without it the binary runs the same.
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /out/coroom-server /usr/local/bin/coroom-server
COPY --from=build --chown=65532:65532 /out/data /data
ENV COROOM_DATA_DIR=/data \
    COROOM_BIND_UDP=[::]:4433 \
    COROOM_BIND_TCP=[::]:8443 \
    RUST_LOG=info
VOLUME ["/data"]
EXPOSE 4433/udp 8443/tcp
USER nonroot:nonroot
ENTRYPOINT ["/usr/local/bin/coroom-server"]
