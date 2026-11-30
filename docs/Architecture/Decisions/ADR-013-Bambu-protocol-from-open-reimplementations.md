# ADR-013 The Bambu protocol from open re-implementations

- **Status:** accepted (owner decision D-3, 2026-11-30). The details are verified in spike [[LAY-20]].
- **Context:** Bambu Studio is derived from AGPL software but talks to printers through a proprietary `bambu_networking` plugin. Community projects re-implemented it as open source (for example ClusterM/open-bamboo-networking and its forks, which offer LAN discovery, MQTT, file transfer, camera and cloud printing). There is also an OrcaSlicer fork that restored direct printing.
- **Decision:** we read those open re-implementations and their diffs as **protocol documentation**, and we implement the protocol in Rust inside the Bambu adapter of PrinterAccess (with attribution under ADR-012). We support two transports behind one adapter:
  1. **LAN** (MQTT/TLS 8883, FTPS 990, camera). This is the default, needs no internet and works with Developer Mode.
  2. **Cloud MQTT**, as the open plugins do. It keeps Bambu Handy working without Developer Mode, at the cost of an internet dependency. It is optional and evaluated in the spike.
- **Rule:** we do not embed or distribute keys or certificates extracted from Bambu software. If a transport only works with such material, it is documented as unsupported. Developer Mode is the supported LAN path.
- **Research result ([[Architecture/Printer-protocols/Bambu-LAN]]):** without Developer Mode, every control command must be signed with Bambu's shared app key, which only ships inside Bambu's own software. By the rule above, lay3r therefore supports Bambu control **only with Developer Mode**. Without it the printer is monitor-only (status, temperatures, progress). The cloud transport also needs a Bambu account token and an internet connection, so it stays optional and is not planned before M3.
- **Consequences:** The capability set per printer also says *which* transport is active. The recorded traffic from the spike becomes the contract-test fixtures.
