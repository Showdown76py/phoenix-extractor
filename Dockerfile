FROM rust:1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
RUN cargo build --release --locked

FROM ubuntu:24.04
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
  squashfs-tools brotli xvfb openbox imagemagick dbus gnome-keyring \
  mesa-vulkan-drivers libvulkan1 libgl1 libegl1 libasound2t64 libpulse0 libxkbcommon0 libxkbcommon-x11-0 \
  libx11-xcb1 libxcb1 libxcb-xkb1 libxcursor1 libxi6 libxrandr2 libwayland-client0 \
  libfontconfig1 fonts-dejavu-core libnss3 libgtk-3-0t64 libgbm1 libcups2t64 \
  && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/phoenix-extractor /usr/local/bin/
ENV PHOENIX_EXTRACTOR_CONTAINER=1
ENTRYPOINT ["phoenix-extractor"]
