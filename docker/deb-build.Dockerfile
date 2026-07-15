# Build image for producing the .deb package. Bakes dpkg and uv so
# `just build-deb` reuses a cached image instead of reinstalling them on
# every run. Referenced by the `build-deb` recipe in the justfile.
FROM python:3.12-slim

RUN apt-get update -qq \
    && apt-get install -y -qq --no-install-recommends dpkg \
    && rm -rf /var/lib/apt/lists/* \
    && pip install --no-cache-dir uv

WORKDIR /workspace
