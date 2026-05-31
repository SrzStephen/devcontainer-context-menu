FROM debian:bookworm

COPY debian/build/*.deb /tmp/pkg.deb
RUN apt-get update && apt-get install -y --no-install-recommends /tmp/pkg.deb

COPY tests/deb/test.sh /test.sh
CMD ["/bin/bash", "/test.sh"]
