# The container the Android end-to-end tests boot Cuttlefish in
# (scripts/android/cuttlefish/cuttlefish.sh builds it; docs/tooling/android.md).
# Ubuntu plus Google's cuttlefish-base package, both pinned: the device images
# and the host tools come from the build cuttlefish.sh fetches, this image only
# supplies the launcher's system side (crosvm's runtime, the network helpers).
FROM ubuntu:24.04@sha256:168a88cc61bdd95c8f871e3903d4e0a525e340c2b28a70dadd6d1503ecc7c391

ARG CUTTLEFISH_BASE_VERSION=1.57.15

RUN apt-get update \
 && apt-get install -y --no-install-recommends curl ca-certificates gnupg iproute2 iptables \
        kmod procps udev python3 libgl1 libegl1 mesa-vulkan-drivers \
 && curl -fsSL https://us-apt.pkg.dev/doc/repo-signing-key.gpg -o /etc/apt/trusted.gpg.d/artifact-registry.asc \
 && echo "deb https://us-apt.pkg.dev/projects/android-cuttlefish-artifacts android-cuttlefish main" \
        > /etc/apt/sources.list.d/cuttlefish.list \
 && apt-get update \
 && cd /tmp && apt-get download "cuttlefish-base=${CUTTLEFISH_BASE_VERSION}" \
 && apt-get install -y --no-install-recommends ./cuttlefish-base_*.deb \
 && rm -f /tmp/cuttlefish-base_*.deb && rm -rf /var/lib/apt/lists/*

COPY container-init.sh /usr/local/bin/legaia-cf-init
ENTRYPOINT ["/usr/local/bin/legaia-cf-init"]
CMD ["sleep", "infinity"]
