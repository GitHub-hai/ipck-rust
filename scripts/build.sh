#!/bin/bash
# Build the container image.
set -e

IMAGE="${IMAGE:-ipck}"
TAG="${TAG:-latest}"
VERSION="${VERSION:-$(git describe --tags --always 2>/dev/null || echo dev)}"
BUILD_DATE="${BUILD_DATE:-$(date +%Y-%m-%d)}"

echo ">>> Building ${IMAGE}:${TAG} (version=${VERSION}, date=${BUILD_DATE})"

docker build \
  --build-arg "VERSION=${VERSION}" \
  --build-arg "BUILD_DATE=${BUILD_DATE}" \
  -t "${IMAGE}:${TAG}" \
  .

echo ">>> Done: ${IMAGE}:${TAG}"
