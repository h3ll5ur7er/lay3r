# Bambu LAN

> [!NOTE]
> Protocol facts distilled from the research notes and sources of **open-bamboo-networking** (ClusterM, AGPL-3.0-or-later), an open re-implementation of Bambu's networking plugin. File references point into that project. No code and no key material were copied (ADR-012, ADR-013). Spike [[LAY-20]] verifies these facts on the real printers.

[TOC]


Distilled from **open-bamboo-networking** (OBN, ClusterM), licence **AGPL-3.0-or-later**
(`LICENSE`: "GNU Affero General Public License ... either version 3 of the License, or (at your
option) any later version"). Facts only; no code copied. Citations are paths inside the OBN repo
(`research/…` = reverse-engineering notes, `src/…` = the plugin's implementation). Where OBN's
evidence is single-model (mostly P2S/"N7", some X2D/"N6", H2C, P1S) that is stated.

Terms: **serial** = `dev_id` = SSDP `USN`; **access code** = 8-char LAN code shown on the printer.

---

## 1. Discovery (SSDP)

- Printers broadcast **SSDP `NOTIFY`** UDP datagrams to **`255.255.255.255:2021`** (source port 2021),
  about every **5 s**. Listen on **UDP :2021** (bind `INADDR_ANY`, `SO_REUSEADDR`, `SO_BROADCAST`).
  The `Host: 239.255.255.250:1990` header is informational only — older docs that said "listen on
  1990" were wrong. [research/06.01-ssdp.md; src/agent.cpp:2597 `start(2021, …)`; src/ssdp.cpp]
- OBN additionally joins multicast `239.255.255.250` best-effort ("some models also advertise on
  239.255.255.250"). [src/ssdp.cpp:268-280]
- Live sample (P2S, verbatim):

```http
NOTIFY * HTTP/1.1
Host: 239.255.255.250:1990
Server: UPnP/1.0
Location: 10.13.1.30
NT: urn:bambulab-com:device:3dprinter:1
NTS: ssdp:alive
USN: 22E8BJ610801473
Cache-Control: max-age=1800
DevModel.bambu.com: N7
DevName.bambu.com: 3Д принтерик
DevConnect.bambu.com: cloud
DevBind.bambu.com: occupied
Devseclink.bambu.com: secure
DevInf.bambu.com: wlan0
DevVersion.bambu.com: 01.02.00.00
DevCap.bambu.com: 1
```

| Header | Meaning |
|---|---|
| `Location` | printer **IPv4, no URL scheme** |
| `USN` | **serial** (MQTT topic id, TLS CN) |
| `DevModel.bambu.com` | model code (`N7`=P2S, `N6`=X2D in OBN captures; `C11`/`C12`=P1P/P1S per research/12.08) |
| `DevName.bambu.com` | user-visible name, **UTF-8** |
| `DevConnect.bambu.com` | `lan` = LAN-Only mode on, `cloud` = cloud mode (UI setting, not reachability) |
| `DevBind.bambu.com` / `Devseclink.bambu.com` | bind state (`occupied`…), security link (`secure`…) |
| `DevInf.bambu.com` / `DevVersion.bambu.com` / `DevCap.bambu.com` | interface (`wlan0`), version string, capability int |

[research/06.01-ssdp.md]

**Parsing (as OBN does):** accept any start line containing `HTTP/1.`; split lines on `\n`
(strip `\r`), stop at blank line; header = text before first `:`, trimmed; **lower-case header
names** for lookup. Drop packets lacking `USN` or `DevModel.bambu.com` (filters Chrome DIAL etc.).
If `Location` is missing use the UDP source IP. Zero-length / oversize datagrams must not kill the
listener. [src/ssdp.cpp:112-146, 380-393, 365-375]

---

## 2. LAN MQTT

| Item | Value | Source |
|---|---|---|
| Endpoint | `mqtts://<ip>:8883` (TLS). Some firmware also has plaintext **:1883**; stock uses TLS | research/06.02-mqtt.md; src/lan_session.cpp:158 |
| Username / password | `bblp` / access code | research/06.02-mqtt.md |
| Request topic | `device/<serial>/request` (client → printer) | src/lan_session.cpp:70-78 |
| Report topic | `device/<serial>/report` (telemetry **and** all command acks; no separate ack topic) | research/06.02-mqtt.md |
| QoS | **0** for subscribe and publish | src/lan_session.cpp:109, include/obn/mqtt_client.hpp:48,76-78 |
| Keepalive | OBN uses **20 s** on LAN (60 s on cloud) | src/lan_session.cpp:29, src/cloud_session.cpp:211 |
| Client id | any; printer accepts any id. OBN: `obn-<hex>-<ticks>` (comment says Studio uses `bblp/<rand>`-like) | src/lan_session.cpp:31-40 |
| Retain | false | src/lan_session.cpp:206 |

CONNACK `4`/`5` = wrong access code (OBN maps both to "wrong code"). [src/lan_session.cpp:112-125]

**TLS.** Leaf is **`CN=<serial>`, no IP/DNS SAN**; set **SNI = serial**. The same leaf is served on
:8883, :990, :6000 and :322. Issuer is a per-model "BBL Device CA …" (e.g. `BBL Device CA N7-V2`,
`O1C2-V2`, `N6-V2`) that is **not** in Studio's `printer.cer` bundle (which holds `BBL CA`,
`BBL CA2 RSA`, `BBL CA2 ECC`), so a plain chain verify fails. The Device CA itself chains to
`BBL CA2 RSA`; it is handed out as the 2nd PEM of `printer_cert` in the `app_cert_install` reply.
[research/06-channels.md "Optional certificate check"; research/10.06-lan-tls-and-access-codes.md]

OBN's verification policy [src/agent.cpp:266-299; src/lan_tls.cpp:403-442; src/mqtt_client.cpp:245-300]:
1. On first connect (no stored cert) it does a **TOFU snapshot**: TLS to `<ip>:8883` with
   `SSL_VERIFY_NONE`, SNI=serial, saves the peer leaf to disk (also seeds the RSA key used for
   `url_enc`). [src/cert_store.cpp:178-215]
2. Trust store = `printer.cer` + pinned leaf; `X509_V_FLAG_PARTIAL_CHAIN`; hostname check against
   the **serial** with `X509_CHECK_FLAG_ALWAYS_CHECK_SUBJECT` (needed since OpenSSL 4.1 no longer
   falls back to CN when SAN absent). `lan_tls_skip_verify=1` disables everything.
   For rustls this means a custom `ServerCertVerifier` (CN match, pinned leaf / Device-CA chain).

**Reconnect / sessions.** P1-series boards have **~2 concurrent LAN MQTT slots** (one is kept by the
printer's own cloud link). A session not closed with MQTT `DISCONNECT` stays as a ghost until ~1.5×
keepalive, causing "connection refused / works on second try". OBN: always send DISCONNECT, keepalive
20 s, flat **1 s** reconnect delay (no exponential backoff), ignore disconnects before first CONNACK.
[src/mqtt_client.cpp:356-368, 538-547; src/lan_session.cpp:18-29, 127-145; STATUS.md:244]

---

## 3. Getting state

**Request** (Studio builder, verbatim) [research/12.01-status.md "pushing.pushall"]:

```json
{"pushing":{"sequence_id":"20001","command":"pushall","version":1,"push_target":1}}
```

- No `pushing` ack. Reply is a `print.push_status` (usually `msg: 0` full snapshot) whose
  `sequence_id` is printer-chosen (e.g. `"2021"`), **not** an echo. Studio rate-limits pushall
  (≈3 s, `REQUEST_PUSH_MIN_TIME`). `{"pushing":{"sequence_id":"…","command":"start"}}` / `stop` toggle
  continuous push. [research/12.01-status.md; research/06.02-mqtt.md]
- OBN's own kickstart uses `"sequence_id":"0"`. [src/agent.cpp:3351]
- `pushall` and `info.get_version` work **unsigned** even on secured firmware (X2D). [research/10.04-mqtt-signing.md]
- Firmware info: `{"info":{"sequence_id":"20003","command":"get_version"}}` → `info.module[]`
  (`name`, `product_name`, `sw_ver`, `sn`, …). [research/12.01-status.md]

**sequence_id rules** [research/06.02-mqtt.md "MQTT sequence_id"; include/obn/mqtt_seq.hpp]:
- Decimal **string**; Studio uses a process-wide counter in **20000–29999**; cloud-originated
  commands use `"0"`. Firmware echoes it in acks → match on `(section, command, sequence_id)`.
- Reusing the same id across restarts (e.g. always `"20001"`) → `mqtt message verify failed`,
  `err_code 84033544`. OBN: random seed once, increment, map into 20000–29999.
- Keep ≤ 2 147 483 647: AMS commands with larger ids **hang and reboot the AMS** (so no epoch-ms).
- Signed frames with id < **2000** are rejected (`84033545`) on X2D. [research/10.04-mqtt-signing.md]
- String vs number: P1S accepts string; one P2S cloud report claims number required — unresolved.

**Report envelope:** `{"print":{"command":"push_status","msg":0,"sequence_id":"2021","gcode_state":"IDLE",…}}`.
`msg: 0` = full, `msg: 1` = **differential** (unchanged fields omitted; "other models may omit keys";
P1/A1 are noted as sending partial reports). Studio may re-`pushall` if diffs look broken.
[research/12.01-status.md; research/12.01.01-fields-job.md]
→ **Merge rule (implementer inference consistent with the above):** keep a per-printer JSON state,
deep-merge each `print` object (objects merge key-wise, scalars overwrite, absent = unchanged);
arrays (`ams.ams[]`, `tray[]`) are best merged by their `id` field, since a steady tray can arrive as
only `{"id":"N","state":9}`. [research/12.01.03-fields-ams.md]. Full `push_status` arrives ~1/s on
H2C idle or printing. [research/12.01.01-fields-job.md]

**Key fields** (`print.*`) [research/12.01.01-…job.md, 12.01.02-…thermal-fans.md, 12.01.03-…ams.md, 12.01.06-…errors.md]:

| Field | Type | Notes |
|---|---|---|
| `gcode_state` | string | `IDLE`, `RUNNING`, `PAUSE`, `FINISH`, `FAILED`, … (also `PREPARE` seen in community; not listed by OBN) |
| `mc_percent` | int | progress % (Studio primary; `percent` is legacy alias) |
| `mc_remaining_time` | int | remaining **minutes** (P2S); `remain_time` duplicate |
| `layer_num` / `total_layer_num` | int | current / total layers |
| `nozzle_temper` / `nozzle_target_temper` | number | °C |
| `bed_temper` / `bed_target_temper` | number | °C |
| `nozzle_diameter` | **string** | e.g. `"0.4"`; `nozzle_type` e.g. `"HS01"` |
| `subtask_name`, `gcode_file`, `task_id` | string | job name; active plate path (e.g. `/data/Metadata/plate_1.gcode`); printer-assigned task id (LAN `project_file` sends `"0"`) |
| `spd_lvl` / `spd_mag` | int | speed level / % |
| `print_error` | int | active print error code; also `mc_print_error_code` (str), `mc_err`, `fail_reason` |
| `hms[]` | array | `{attr, code, ts_boot, ts_unix}` |
| `fun` | hex string | capability bits; **bit 29 set = Developer Mode OFF (secured)**, clear = Dev Mode ON; bit 31 = `:6000`/`brtc` upload support |
| `ipcam.rtsp_url` | string | `rtsps://…` when LAN liveview on, `"disable"` when off |

HMS decode: `attr` bits 31-24 module_id, 23-16 module_num, 15-8 part_id; `code` bits 31-16 level
(1 Fatal, 2 Serious, 3 Common, 4 Info), 15-0 msg_code. Long code = hex `MMNNPPRRLLCCCC`.
[research/12.01-status.md "hms[]"]

**AMS** (`print.ams`): `ams.ams[]` units `{id, humidity, humidity_raw, temp, info, tray[]}`;
`ams.tray_exist_bits` (hex, presence source of truth), `ams.tray_now` (active tray id),
`vir_slot[]` external spool (`id` `"254"`/`"255"`). Tray: `id` `"0"`-`"3"`, `tray_type` (`PLA`…;
empty = unknown/cleared), `tray_color` **RGBA hex without `#`** (e.g. `FFFFFFFF`), `cols[]` multi-colour,
`tray_info_idx` (e.g. `GFA00`), `nozzle_temp_min/max` (strings), `remain` % (`-1` unknown),
`tray_uuid`/`tag_uid`, `state` bitmask (extended firmware steady values 8 empty / 9 spool no
metadata / 10 empty with cached profile / 11 configured; check `tray_type` non-empty, since "Clear"
keeps `state` 11 with blanked fields). [research/12.01.03-fields-ams.md]

---

## 4. Printing over LAN

### 4a. Upload transports (two, model-dependent)

**FTPS :990** (vsftpd 3.0.5) — X1/P1/A1-class and older; on P2S/H2 only external USB storage.
[research/06.03-ftps.md; research/08.08-print-abi.md §8.8.6; src/ftps.cpp]

- **Implicit TLS** right after TCP connect (no `AUTH TLS`); `220` banner arrives after handshake.
  Same `CN=<serial>` leaf; OBN sets SNI=serial.
- Login: `USER bblp` → `331` → `PASS <code>` → `230`. Then mandatory **`TYPE I`**, **`PBSZ 0`**,
  **`PROT P`** (all `200`). [src/ftps.cpp:543-559]
- **PASV only** (`PORT` unsupported; stock also used `EPSV` → `229 (|||50077|)`). The PASV tuple IP
  is often `0.0.0.0`/unreachable → **connect the data socket to the control host**, use only the port.
- **Delayed data-channel TLS:** TCP-connect data port → send `STOR <name>` → wait for `150` → *then*
  TLS handshake on data socket → send bytes → **TLS close_notify** (a bare FIN makes vsftpd answer
  `426`) → close → read `226`. Handshaking before `150` hangs. [src/ftps.cpp:571-720]
- **TLS session reuse:** OBN reuses the control session on the data channel (`SSL_set_session`),
  but notes Bambu's vsftpd does **not** require it today (portability only). [src/ftps.cpp:610-617]
- No `MLSD` (use `LIST`), `NLST` unreliable, no `REST`/`APPE`, no pipelining, idle drop ~5 min.
- **Target path:** stock uploads to the **FTPS root** (`ftp_folder` empty), name
  `<project>.gcode.3mf`. OBN, if asked for `/sdcard/…` or `/usb/…`, CWD-probes `/sdcard`, `/usb`, `/`
  (comment: "X1 / P1 (where `/sdcard` really exists)"; A1/A1 mini/P2S expose storage as root).
  P2S root = USB stick contents (0 entries without stick, internal eMMC unreachable); H2 = external
  only. [src/print_job.cpp:206-249, 490-520; research/09.06-commands.md §9.6.1.1; research/16-quirks.md]
- Studio's `verify_job` preflight: `STOR verify_job` of a tiny file; no `150` = no writable storage.

**TLS :6000 "brtc" chunked upload** — P2S/H2/X2D class (`print.fun` bit 31). Custom 16-byte framed
protocol: login sub-channel with `bblp`+code, setup JSON `mtype` 12291, then `cmdtype 5` init / chunks
(`chunk_size` KiB from reply, all chunks back-to-back, MD5 on last, single terminal reply) into
`storage:"emmc"`. Print with `url: brtc://emmc/<name>`. Full wire spec: research/06.04-port-6000.md.
Optional for lay3r (FTPS path works where storage exists).

### 4b. `project_file` MQTT command

Stock LAN print (P2S, Developer Mode, captured) — verbatim except `url` (Dev Mode needs cleartext
`url`; secured firmware needs `url_enc` instead) [research/08.08-print-abi.md "MQTT project_file payload"]:

```json
{"print":{"sequence_id":"20001","command":"project_file","param":"Metadata/plate_1.gcode",
 "project_id":"0","profile_id":"0","task_id":"0","subtask_id":"0","subtask_name":"test",
 "file":"test.gcode.3mf","url":"ftp://test.gcode.3mf","md5":"from_sd_card",
 "bed_type":"textured_plate","bed_leveling":false,"flow_cali":false,"vibration_cali":false,
 "layer_inspect":true,"timelapse":true,"use_ams":true,"ams_mapping":[3,-1,-1],
 "ams_mapping2":[{"ams_id":0,"slot_id":3},{"ams_id":255,"slot_id":255},{"ams_id":255,"slot_id":255}],
 "auto_bed_leveling":0,"cfg":"4","extrude_cali_flag":0,"extrude_cali_manual_mode":0,"nozzle_offset_cali":2}}
```

| Field | Meaning [research/08.08-print-abi.md; src/print_job.cpp:338-452] |
|---|---|
| `param` | plate G-code inside the 3MF: `Metadata/plate_<N>.gcode` (N≥1). **Never encrypt** (→ `0500-4003`) |
| `project_id`,`profile_id`,`task_id`,`subtask_id` | strings, `"0"` on LAN |
| `subtask_name` | shown on printer screen (project name, no extension) |
| `file` | basename of uploaded file, no leading `/` (e.g. `foo.gcode.3mf`) |
| `url` | **how firmware finds the file**: `ftp://<name>` after FTPS root upload (also `ftp:///<name>` accepted = pre-pushed file); `brtc://emmc/<name>` after :6000 upload; `file:///<abs path>` for a file already on storage (observed `file:///media/usb0/cache/<name>.gcode.3mf`, `file:///media/usb0/<name>`); `https://` = cloud only |
| `url_enc` | secured firmware: Base64 RSA-PKCS#1 v1.5 (≤245-byte blocks) of `url` under the printer leaf public key; cleartext `url` then dropped. Dev Mode **ignores** `url_enc` and requires `url` |
| `md5` | stock always literal `"from_sd_card"` (others use real MD5s; wrong value can give `0x0500403F`/`84033544`) |
| `bed_type` | `auto` default, or `textured_plate`, `supertack_plate`, … |
| `bed_leveling`,`flow_cali`,`vibration_cali`,`layer_inspect`,`timelapse`,`use_ams` | booleans from the print dialog |
| `ams_mapping` | int array: index = filament slot in 3MF, value = global tray id (`-1` none, `255` virtual/external); empty → `[]`. 2×AMS fw 01.10: must have **8 elements** or the command is silently ignored (#2732) |
| `ams_mapping2` | `[{ams_id,slot_id}]` per filament; `255/255` = external; preferred by newer firmware; always emitted (`[]` if empty) |
| `nozzle_mapping` | only on multi-extruder printers |
| `auto_bed_leveling` | int 0 off / 1 on / 2 auto |
| `nozzle_offset_cali` | int 0 off / 2 auto |
| `extrude_cali_flag` | int 0 off / 1 / 2 auto (flow dynamics cali) |
| `extrude_cali_manual_mode` | int 0 auto / 1 manual; omit when unset (-1) |
| `cfg` | **string** bitmask: bit0 (1) ext. spool change assist, bit2 (4) timelapse to internal storage |
| `slicer_uid` | optional string |

- Ack: `print.project_file` on `report` echoing `sequence_id` (`result` `success`/`SUCCESS`/`fail`,
  compare case-insensitively); new `task_id` appears in a later `push_status` (~2 s). Do **not** also
  start the same job via cloud (`0500_4004` duplicate). [research/12.01.01-fields-job.md; research/08.08-print-abi.md]
- **Contradiction to `file:///sdcard/...` assumption:** no OBN capture uses `/sdcard/`. Stock LAN
  print after an FTPS upload uses `ftp://<name>`; `file://` is used only for files already on
  storage, with `/media/usb0/...` paths on P2S/X2D. Paths on X1/P1/A1 not captured by OBN.
- **Plain `.gcode`:** OBN documents only `print.gcode_file` as a legacy X1-era command with a fixed
  on-printer path `{"print":{"sequence_id":"20000","command":"gcode_file","param":"/usr/etc/print/auto_cali_for_user.gcode"}}`,
  "Not live-probed". OBN/stock never print plain uploaded G-code; ship `.gcode.3mf`.
  [research/12.10-print-options-calib.md]

---

## 5. Control commands (`print` family; all need signing when Dev Mode is off)

Verbatim Studio shapes [research/12.03-print-job.md; research/12.15-gcode-line.md]:

```json
{"print":{"sequence_id":"20000","command":"pause","param":""}}
{"print":{"sequence_id":"20000","command":"resume","param":""}}
{"print":{"sequence_id":"20000","command":"stop","param":""}}
{"print":{"sequence_id":"20000","command":"print_speed","param":"2"}}
{"print":{"sequence_id":"20014","command":"gcode_line","param":";comment\n"}}
```

- `stop`/`resume` optionally carry `job_id` and `err` (HMS context, `param:"reserve"`).
- `print_speed.param` = stringified `DevPrintingSpeedLevel`; OBN gives no value table. Community
  convention (not from OBN): 1 silent, 2 standard, 3 sport, 4 ludicrous.
- `gcode_line` ack: `{"print":{"command":"gcode_line","sequence_id":"20014","param":";obn-probe","result":"SUCCESS","reason":"SUCCESS","err_code":0,"is_from_mqtt":true}}`.
  Secured firmware: send `param_enc` **only** (cleartext+enc together is rejected); Dev Mode: cleartext only.
  Optional `user_id`. [research/10.03-mqtt-field-encryption.md "gcode_line matrix"]
- Also: `clean_print_error` (`subtask_id`, `print_error` int), `skip_objects` (`obj_list` int array).
- Prefer structured commands where advertised (`back_to_center`, `set_nozzle_temp`, …) over gcode_line.

---

## 6. Authorization / Developer Mode / LAN-only

[research/10-non-developer-mode-signing.md; 10.01-overview.md; 10.03; 10.04; README.md "Option A/B"]

- **Developer Mode** (printer toggle) is the only firmware bypass. **On:** no signature check,
  cleartext `url`/`param` required. **Off ("secured"):** every MQTT payload whose top level is
  `"print"` (project_file, pause/resume/stop, gcode_line, even read-only calibration gets) or
  `"upgrade"` must carry a signed `header`, and `url`/`param` must be `*_enc`. Unsigned →
  `"MQTT Command verification failed"`, `err_code 84033543` (printer screen too). `pushing`,
  `info`, `system`, `security.app_cert_install` stay unsigned.
- **LAN-Only mode does NOT disable the checks.** README says to enable both LAN-only and Developer
  mode (P1S: Nut → WLAN; P2S/X2D/H2: Settings → LAN Only Mode, plus "LAN Only Liveview" for RTSP).
  Dev Mode implies no cloud (research/10.02-secrets.md: "since it is LAN-only").
- **Which firmware:** OBN gives **no version cut-off**; all observations (P1S 01.07/01.10, X1C 01.12,
  P2S, X2D/H2C 01.02) show enforcement whenever Dev Mode is off. Detect at runtime via
  **`print.fun` bit 29** (set = secured). Do not use `flag3` bit 16 (that is ext. change assist).
- **Envelope** (shape): `{"header":{"cert_id":"<serial-hex-lower><issuer RFC4514>","payload_len":N,
  "sign_alg":"RSA_SHA256","sign_string":"<b64>","sign_ver":"v1.0"},"print":{…}}`. Signature is
  RSA-SHA256 PKCS#1 v1.5 over the exact bytes `{"print":<same bytes as on wire>}`; no canonicalisation,
  byte-identical requirement. The printer must first trust the app cert via `security.app_cert_install`
  (RAM-only, re-install after reboot); unknown cert → `84033545`.
- **Key material:** signing uses Bambu's **shared slicer/app private key**, which ships inside the stock
  Bambu plugin binary (older agents also fetched an encrypted copy from Bambu's cert API). OBN **does not
  distribute** it: the user must place `slicer_cert.pem`, `slicer_key.pem`, `slicer_crl.pem` in the
  config dir; without them nothing is signed and OBN tells users to use Developer Mode.
  [README.md "Option B"; src/signing.cpp:41-80, 240-330]. Field encryption uses only the printer's own
  leaf public key (from TLS TOFU or `app_cert_install` reply). **lay3r recommendation: require
  Developer Mode** (AGPL project shouldn't embed Bambu's key).

---

## 7. Camera

**RTSPS :322** (X1/X1C/X1E, P2S, H-series, X2D; STATUS.md also lists P1S, but README states P1S serves
MJPEG and :322 is closed on a P1S) [research/06.05-rtsp.md; README.md:389-390; STATUS.md:494-495]
- URL `rtsps://bblp:<code>@<ip>:322/streaming/live/1` (plain RTSP :554 also exists). Same `CN=<serial>`
  TLS leaf. Server is **live555**, `401` with **Digest** auth (realm `LIVE555 Streaming Media`).
- H.264 over RTP; with `RTP/AVP/TCP;unicast;interleaved=0-1` video on ch 0, RTCP SRs on ch 1 —
  send RTCP receiver reports (X1C report of stream going silent after ~10 s, unconfirmed cause).
- Take geometry from SDP `sprop-parameter-sets` SPS (P2S 1920x1080@30; X1 reports 1168x720@~24.7).
- `push_status.ipcam.rtsp_url` = `"disable"` when "LAN Only Liveview" is off → camera unavailable.
  [src/agent.cpp:1674-1700]

**MJPEG over TLS :6000** (A1, A1 mini, P1P, P1S; tested on P1S) [stubs/BambuSource.cpp:39-54, 1079-1098; research/06.04-port-6000.md]
1. TCP + implicit TLS to `<ip>:6000` (leaf `CN=<serial>`).
2. Send one **80-byte auth packet** (little-endian):
   `[0..3]=0x40` (payload size), `[4..7]=0x3000` (type auth), `[8..11]=0`, `[12..15]=0`,
   `[16..47]` username `bblp` ASCII NUL-padded to 32, `[48..79]` access code NUL-padded to 32.
3. Printer streams frames forever: **16-byte header** (`payload_size` u32, `itrack` u32, `flags` u32,
   pad u32) + `payload_size` bytes of JPEG (`FF D8 … FF D9`).
- Reject = 16-byte header `[size=8, 0x0003013f]` + `FF FF FF FF 00 00 00 00` + FIN → LAN liveview disabled.
- P1S :6000 accepts **max 2 concurrent camera streams**; 3rd is accepted but stalls (#2757).
- Do not confuse with :6000 file-browser framing (`0x0101013f` login, 16-byte login payload).

---

## 8. Model differences and pitfalls

| Topic | X1/X1C | P1P/P1S | A1 / A1 mini | P2S / H2 / X2D (newer) |
|---|---|---|---|---|
| Camera | RTSPS :322 | MJPEG :6000 (README) | MJPEG :6000 | RTSPS :322 |
| Upload | FTPS (`/sdcard` per OBN comment) | FTPS (`/sdcard` per OBN comment) | FTPS (storage as root); some A1 fw have broken :6000 browser | :6000 brtc preferred; FTPS = USB only (H2 external only, P2S `550` without stick) |
| MQTT slots | — | ~2 (one used by cloud) | — | several :6000 sessions allowed |
| Reports | full | partial (`msg:1`) noted | partial noted | full ~1/s (H2C) |

Sources: README.md:389-390, 505; research/16-quirks.md; research/09.06-commands.md; src/print_job.cpp:206-214;
STATUS.md:244; research/12.01.01-fields-job.md TODO. X1/P1/A1 rows are less evidenced (author owns P2S).

Pitfalls:
- **sequence_id** discipline (§3): unique per command, string, 20000–29999, never reuse after restart.
- **Ghost MQTT sessions** on P1 (§2): always DISCONNECT; short keepalive; flat retry.
- **FTPS dialect** (§4a): PASV host rewrite, data TLS after `150`, close_notify before `226`.
- **TLS**: CN-only leaf, SNI=serial, Device CA not in bundle → pin leaf (TOFU) or skip verify.
- **AMS mapping** length (8 for 2×AMS on fw 01.10) or the job is silently ignored.
- **Dev Mode vs secured** need opposite payloads (`url` vs `url_enc`); read `fun` bit 29.
- **Merge `msg:1` diffs**; never treat a missing key as zero.
- Upload uses `md5:"from_sd_card"`; `param` stays cleartext; `file`/`url` have no leading `/`.
- MQTT message size: OBN gives no limit; :6000 raw frames are capped at 256 KiB (research/09.06).
- H2C/H2D :6000 model-history ring holds 8 entries; uploading into a full ring evicts the oldest (research/06.04).

---

## 9. Cloud MQTT (summary)

Broker `us.mqtt.bambulab.com:8883` (or `cn.mqtt.bambulab.com`), TLS against public CAs, same topics
and JSON. Username **`u_<user_id>`**, password = **OAuth access token** from Bambu account login
(Bearer token of the cloud REST API). Client id `u_<user_id>_<hex>` in OBN; keepalive 60 s. Account can
publish `…/request` and subscribe `…/report` only; wildcards rejected. Cloud-dispatched commands carry
`sequence_id "0"` and are signed by Bambu's service cert. Access code for LAN can be fetched from cloud
REST (`dev_access_code`). [research/06.02-mqtt.md; src/cloud_session.cpp:22-30,195-211; research/06-channels.md]
