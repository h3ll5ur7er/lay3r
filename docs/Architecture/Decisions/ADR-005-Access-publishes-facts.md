# ADR-005 ResourceAccess may publish facts to the bus

- **Status:** accepted (a deliberate deviation from strict iDesign)
- **Context:** Printers push telemetry. In strict iDesign, ResourceAccess only answers calls.
- **Decision:** PrinterAccess (and later CameraAccess) may **publish facts** to the EventBus: time-stamped observations ("nozzle 214.6 °C", "line 81 212 acknowledged", "print finished"). It never publishes decisions and never calls upward. Managers subscribe and decide.
- **Consequences:** Event payloads are contracts. They are versioned in `contracts`, with consumer-driven tests (hidden coupling FM–PM).
