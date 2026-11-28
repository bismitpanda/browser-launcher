FROM ubuntu:26.04

ARG SAMPLY_VERSION
ARG SAMPLY_SHA256

ENV DEBIAN_FRONTEND=noninteractive

RUN apt-get update \
 && apt-get install -y --no-install-recommends \
    xvfb xdotool x11-utils imagemagick bash-builtins jq libcap2-bin procps time ca-certificates curl xz-utils \
    heaptrack linux-perf fonts-dejavu-core \
    libxcb1 libxkbcommon0 libxkbcommon-x11-0 libvulkan1 mesa-vulkan-drivers \
    libegl1 libegl-mesa0 libwayland-client0 libwayland-egl1 \
 && rm -rf /var/lib/apt/lists/*

RUN curl -fsSLo /tmp/samply.tar.xz \
    "https://github.com/mstange/samply/releases/download/samply-v${SAMPLY_VERSION}/samply-x86_64-unknown-linux-gnu.tar.xz" \
 && echo "${SAMPLY_SHA256}  /tmp/samply.tar.xz" | sha256sum -c - \
 && mkdir /tmp/samply && tar -xJf /tmp/samply.tar.xz -C /tmp/samply \
 && find /tmp/samply -type f -name samply -exec install -m 0755 {} /usr/local/bin/samply \; \
 && rm -rf /tmp/samply /tmp/samply.tar.xz \
 && setcap cap_perfmon,cap_ipc_lock+ep /usr/local/bin/samply \
 && setcap cap_perfmon,cap_ipc_lock+ep "$(readlink -f /usr/bin/perf)"
