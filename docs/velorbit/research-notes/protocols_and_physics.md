# Trainer connectivity protocols and gradient-simulation physics (Linux, FOSS) — notes as of 2026-12-03

Reading notes for the report writer:
- "Read in source" means I downloaded and read the file on 2026-12-03. "Search summary" means the claim comes from a search-result digest and I did not open the page myself; treat those as weaker.
- Repo licence and last-push dates come from the public GitHub API on 2026-12-03.
- I did not open the Bluetooth SIG FTMS PDF or the ANT+ FE-C device profile PDF. Byte layouts below are taken from open-source implementations that agree with each other, not from the specs themselves.
- Anything under "Inferences" is my own reasoning or recollection and has no fetched source behind it.

## 1. Bluetooth FTMS (0x1826): characteristics, opcodes, payloads, update rate, pitfalls

### Takeaway
For a route simulator the essential FTMS flow is: read Feature and the supported ranges, subscribe to Indoor Bike Data (0x2AD2), enable indications on the Control Point (0x2AD9), write Request Control (0x00), then repeatedly write Set Indoor Bike Simulation Parameters (0x11) as a 7-byte little-endian frame. Three independent open-source implementations (pycycling, Auuki, GoldenCheetah) agree on the opcodes and scaling.

### Cited Findings

**Characteristics**
- pycycling uses these FTMS characteristics: 0x2ACC Fitness Machine Feature (read), 0x2AD2 Indoor Bike Data (notify), 0x2AD3 Training Status (notify), 0x2AD6 Supported Resistance Level Range (read), 0x2AD8 Supported Power Range (read), 0x2AD9 Fitness Machine Control Point (write + indicate), 0x2ADA Fitness Machine Status (notify). All use the base UUID `0000xxxx-0000-1000-8000-00805f9b34fb`. Read in source. — [pycycling fitness_machine_service.py](https://github.com/zacharyedwardbull/pycycling/blob/master/pycycling/fitness_machine_service.py)
- GoldenCheetah, on finding the FTMS service, subscribes to Control Point, Indoor Bike Data and Status, and reads the Feature characteristic to learn which targets are supported. It then reads the Power Range or Resistance Range only if the matching target-setting bit is set (power target, resistance target, indoor bike simulation). Read in source. — [GoldenCheetah BT40Device.cpp](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/Train/BT40Device.cpp)
- GoldenCheetah's Indoor Bike Data parser is flag-driven: it checks an "instantaneous power present" flag, an "instantaneous cadence present" flag, and a "more data" flag before reading fields. Read in source. — [GoldenCheetah BT40Device.cpp](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/Train/BT40Device.cpp)

**Control Point opcodes (0x2AD9)**
- Full opcode table as coded in pycycling: 0x00 Request Control, 0x01 Reset, 0x02 Set Target Speed, 0x03 Set Target Inclination, 0x04 Set Target Resistance Level, 0x05 Set Target Power, 0x06 Set Target Heart Rate, 0x07 Start/Resume, 0x08 Stop/Pause, 0x09–0x10 targeted energy/steps/strides/distance/time/HR-zone times, 0x11 Set Indoor Bike Simulation Parameters, 0x12 Set Wheel Circumference, 0x13 Spin Down Control, 0x14 Set Targeted Cadence, 0x80 Response Code. — [pycycling control_point.py](https://github.com/zacharyedwardbull/pycycling/blob/master/pycycling/ftms_parsers/control_point.py)
- Response format is `[0x80][request opcode][result code]`. Result codes: 0x01 success, 0x02 not supported, 0x03 incorrect parameter, 0x04 operation failed, 0x05 control not permitted. — [pycycling control_point.py](https://github.com/zacharyedwardbull/pycycling/blob/master/pycycling/ftms_parsers/control_point.py); same table in [Auuki control-point.js](https://github.com/dvmarinoff/Auuki/blob/master/src/ble/ftms/control-point.js)

**Payload formats**
- Set Indoor Bike Simulation Parameters: `[0x11][wind lo][wind hi][grade lo][grade hi][crr][cw]`, 7 bytes.
  - Wind speed: sint16 LE, 0.001 m/s per count.
  - Grade: sint16 LE, 0.01 % per count.
  - Crr: uint8, 0.0001 per count.
  - Cw (wind resistance coefficient): uint8, 0.01 kg/m per count.
  - Example: wind 0, grade 1.0 %, Crr 0.004, Cw 0.51 → `11 00 00 64 00 28 33`.
  — [pycycling control_point.py](https://github.com/zacharyedwardbull/pycycling/blob/master/pycycling/ftms_parsers/control_point.py)
- Auuki encodes the same frame (`setInt16(1, windSpeed, true)`, `setInt16(3, grade, true)`, `setUint8(5, crr)`), with the same resolutions. It clamps grade to ±40 %, wind to ±35.56 m/s, Crr to 0–0.0254 and Cw to 0–1.86 kg/m. Its defaults are Crr 0.004 and Cw 0.51. Read in source. — [Auuki control-point.js](https://github.com/dvmarinoff/Auuki/blob/master/src/ble/ftms/control-point.js)
- Set Target Power (ERG): `[0x05][lo][hi]`, sint16 LE, 1 W per count. 200 W → `05 C8 00`. — [pycycling control_point.py](https://github.com/zacharyedwardbull/pycycling/blob/master/pycycling/ftms_parsers/control_point.py)
- Set Target Resistance Level: opcode 0x04, resolution 0.1 (unitless). pycycling packs it as a single uint8 (`[0x04][level×10]`); Auuki declares the field as 2 bytes with range −100..100. The two implementations disagree on field width. — [pycycling control_point.py](https://github.com/zacharyedwardbull/pycycling/blob/master/pycycling/ftms_parsers/control_point.py); contradicted on size by [Auuki control-point.js](https://github.com/dvmarinoff/Auuki/blob/master/src/ble/ftms/control-point.js)
- Set Wheel Circumference: opcode 0x12, uint16 LE in 0.1 mm. Auuki's worked example: 2105 mm (700x25C) → `12 3A 52`. — [Auuki control-point.js](https://github.com/dvmarinoff/Auuki/blob/master/src/ble/ftms/control-point.js)
- A third project documenting the protocol lists the same layout (sint16 wind at 0.001 m/s, sint16 grade at 0.01 %, uint8 crr at 0.0001, uint8 cw) and the `0x80, opcode, result` reply. Search summary. — [kinomap-resistance-bridge ftms-protocol.md](https://github-users.yhajoa.workers.dev/ProxiBlue/kinomap-resistance-bridge/blob/main/docs/ftms-protocol.md)

**What Zwift actually sends**
- A GoldenCheetah-users log shows Zwift writing wind speed, grade, Crr ≈ 0.004 and Cw ≈ 0.51 kg/m in the 0x11 frame. Search summary. — [golden-cheetah-users thread](https://groups.google.com/g/golden-cheetah-users/c/NSNTfQMZcfg)
- The FTMS spec section defining the frame is "4.16.2.18 Set Indoor Bike Simulation Parameters Procedure", per a forum answer. Search summary; I did not open the spec. — [Stack Overflow mirror](https://kiwix.lema.org/stackoverflow.com_en_all_2023-11/questions/59653425/zwift-add-resistance-with-ftms-control-point); spec download at [files.bluetooth.com ftms_v1-0-1](https://files.bluetooth.com/download/ftms_v1-0-1)

**Sequencing and pitfalls seen in code**
- GoldenCheetah writes Request Control as the first Control Point command and notes that command results arrive on the same characteristic, which the spec delivers as indications (the code supports falling back to notifications). — [GoldenCheetah BT40Device.cpp](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/Train/BT40Device.cpp)
- pycycling writes all Control Point commands with write-with-response. — [pycycling fitness_machine_service.py](https://github.com/zacharyedwardbull/pycycling/blob/master/pycycling/fitness_machine_service.py)
- Some FTMS devices need Start/Resume (0x07) before they accept 0x11: qdomyos-zwift has a workaround that injects 0x07 when simulation parameters arrive without it ("D500V2 workaround"). — [qdomyos-zwift ftmsbike.cpp](https://github.com/cagnulein/qdomyos-zwift/blob/master/src/devices/ftmsbike/ftmsbike.cpp)
- GoldenCheetah filters duplicate gradient writes on Wahoo devices with the comment "Changing gradient is long on some devices, filter duplicates". — [GoldenCheetah BT40Device.cpp](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/Train/BT40Device.cpp)
- A bikeforums post describes a different grade encoding for 0x11 (raw × 0.01 % − 200 %, wind in km/h with offset). That matches the ANT+ FE-C page 51 encoding, not FTMS, and conflicts with all three code bases above. Search summary. — [bikeforums post](https://www.bikeforums.net/22299398-post38.html)
- An intervals.icu forum post about another Elite trainer says FTMS trainers often need an "unlock" step before accepting commands and that slope control depended on connection order. Search summary, anecdotal. — [intervals.icu forum](https://forum.intervals.icu/t/breakaway-indoor-training-app-now-with-intervals-icu-calendar-integration-workout-of-the-day/4950/158)

### Inferences
- The "unlock step" in the forum post is almost certainly Request Control (0x00); a simulator should send it on every (re)connect and wait for the `80 00 01` indication before sending anything else.
- The Crr field tops out at 0.0255 and Cw at 2.55 kg/m because they are single bytes; Auuki's tighter 0.0254 / 1.86 limits suggest some trainers reject the top of the range.
- Cw in FTMS is the lumped term 0.5 × ρ × CdA in kg/m. Zwift's 0.51 would correspond to, for example, CdA ≈ 0.83 m² at ρ = 1.225, which is far above a real rider, so 0.51 is best read as "what Zwift sends" and not as a physical default. This is my arithmetic, not a sourced statement.
- Because writes are write-with-response and a response indication follows, commands must be serialised (one in flight at a time). Sending a new 0x11 only when grade changes by a threshold (e.g. 0.1 %) and at most about once per second is consistent with what the code bases do, but I found no source stating a recommended rate.
- ERG (0x05), resistance (0x04) and simulation (0x11) are mutually exclusive modes; the last one written wins. qdomyos-zwift's Kickr code comments say the same about the Wahoo protocol ("ERG (0x42) and direct resistance (0x40) override SIM mode").

### Gaps
- Official spec text was not read: exact Indoor Bike Data flag bit positions, the Fitness Machine Status opcodes, and the spec's wording on control timeouts are not confirmed here.
- No source found for a recommended or maximum 0x11 update rate, or for the notify rate of Indoor Bike Data on these specific trainers.
- The correct width of the Set Target Resistance Level parameter is unresolved (pycycling uint8 vs Auuki 2 bytes).

## 2. ANT+ FE-C: data pages and practical Linux support

### Takeaway
FE-C control is four 8-byte acknowledged pages (48 basic resistance, 49 target power, 50 wind resistance, 51 track resistance) plus page 55 for rider/bike configuration; GoldenCheetah has a compact GPL implementation. On Linux, MIT-licensed `openant` (Python) and `incyclist-ant-plus` (Node) are both actively maintained and work with Dynastream USB sticks once a udev rule is installed.

### Cited Findings

**Page numbers and layouts (GoldenCheetah)**
- Page IDs as defined: 0x30 (48) basic resistance, 0x31 (49) target power, 0x32 (50) wind resistance, 0x33 (51) track resistance, 0x36 (54) trainer capabilities, 0x46 (70) request data page, 0x47 (71) command status, 0x10 (16) general FE data, 0x19 (25) trainer-specific data, 0x20 trainer torque, 0x01/0x02 calibration request/progress. ANT+ device type for fitness equipment is 0x11. Capability bits: 0x01 resistance mode, 0x02 power mode, 0x04 simulation mode. Read in source. — [GoldenCheetah ANT.h](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/ANT/ANT.h)
- All control pages are sent as acknowledged data; unused payload bytes are 0xFF. Layouts as coded (payload byte index 0 = page number):
  - Page 48 basic resistance: byte 7 = resistance in 0.5 % units (200 = 100 %).
  - Page 49 target power: bytes 6–7 = uint16 LE in 0.25 W units (watts × 4).
  - Page 50 wind resistance: byte 5 = wind resistance coefficient in 0.01 kg/m, byte 6 = wind speed, byte 7 = drafting factor.
  - Page 51 track resistance: bytes 5–6 = uint16 LE grade, raw = (grade % + 200) × 100, i.e. 0.01 % units with a −200 % offset; byte 7 = Crr in 5×10⁻⁵ units.
  This is a model-generated summary of the source file, not my own line-by-line read. — [GoldenCheetah ANTMessage.cpp](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/ANT/ANTMessage.cpp)
- The same summary flags that GoldenCheetah passes wind speed through as a raw byte with no +127 offset applied, and that no builder for user configuration page 55 was found in that file. — [GoldenCheetah ANTMessage.cpp](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/ANT/ANTMessage.cpp)
- A thisisant.com forum user decoding page 51 used `grade = (hi×256 + lo) × 0.01 − 200`, matching the encoding above, and the device profile section is cited there as 8.8.4. Search summary. — [thisisant forum](https://www.thisisant.com/forum/viewreply/8971)

**FE-C over BLE (Tacx)**
- GoldenCheetah sends the same FE-C page 51 frame over a Tacx BLE UART characteristic ("FE-C over BLE"), with ANT channel number forced to 5, using write-without-response. Read in source. — [GoldenCheetah BT40Device.cpp](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/Train/BT40Device.cpp)
- Auuki also carries a BLE FE-C implementation (`src/ble/fec/`) and a separate ANT stack driven through WebUSB / Web Serial (`src/ant/fec.js`, `web-usb.js`, `web-serial.js`). File listing only; contents not read. — [Auuki repo](https://github.com/dvmarinoff/Auuki)

**Linux libraries**
- `openant` (Python ≥ 3.8, MIT, last push 2026-11-09): provides an ANT base layer, a blocking "easy" API, ANT-FS and ANT+ device profiles. On Linux a udev rule is installed with `sudo python -m openant.udev_rules`. Supported sticks named in the README: ANTUSB2 (USB ID 0fcf:1008) and ANTUSB-m (0fcf:1009). The README states the module is for R&D and "not intended to be used as a reference". Read in source. — [openant README](https://github.com/Tigge/openant)
- `incyclist-ant-plus` (Node, MIT, last push 2026-12-01) is the ANT+ layer used by Incyclist and was forked from `Loghorn/ant-plus`. Search summary plus GitHub API. — [incyclist-ant-plus README](https://app.unpkg.com/incyclist-ant-plus@0.3.5/files/README.md); [incyclist/ant-plus](https://github.com/incyclist/ant-plus)
- `Loghorn/ant-plus` (Node, MIT) was last pushed 2026-02-26. — [Loghorn/ant-plus](https://github.com/Loghorn/ant-plus)
- `incyclist-devices` (MIT, last push 2026-12-02) is the device library of the Incyclist app and supports ANT+ smart trainers and power meters via `incyclist-ant-plus`. Search summary plus GitHub API. — [incyclist-devices on npm](https://www.npmjs.com/package/incyclist-devices); [incyclist/devices](https://github.com/incyclist/devices)

**Relevance to the target trainers**
- Zwift's virtual shifting works only over Bluetooth LE, not ANT+, per DC Rainmaker (comment dated 2025-02-17). — [DC Rainmaker, Rouvy virtual shifting](https://dcrainmaker.com/2025/02/rouvy-adds-zwift-cog-click-ride-virtual-shifting-battle-royale-begins.html)
- One Suito owner reported that switching from Bluetooth to an ANT+ dongle restored gradient resistance. Search summary, anecdotal. — [Zwift forum](https://forums.zwift.com/t/elito-suito-no-resistance-uphill/510566)

### Inferences
- FE-C page 51 carries only grade and Crr; rider/bike weight has to be supplied separately (page 55), otherwise the trainer simulates its default mass. Since GoldenCheetah apparently does not send page 55, a new implementation should check whether `openant` or `incyclist-ant-plus` do.
- For a single-user Linux desktop app, BLE FTMS avoids buying a USB stick; ANT+ is mainly valuable as a fallback when BlueZ misbehaves, and it cannot do Zwift-protocol virtual shifting.
- FE-C grade range from the encoding is −200 % to +455.35 %; the practical limit is the trainer's, not the protocol's.

### Gaps
- The ANT+ FE-C device profile PDF was not opened. Page 55 byte layout (user weight, bike weight, wheel diameter, gear ratio), the wind-speed offset on page 50, and the standard 4 Hz channel period are not confirmed by any fetched source.
- I did not verify whether `openant` ships a ready-made FE-C control class, or which FE-C pages `incyclist-ant-plus` implements.
- No fetched source on ANT+ stick reliability under Linux (USB resets, `libusb` permissions beyond the udev rule).

## 3. Device specifics: Zwift Hub / Cog / Ride, Kickr Core, Elite Suito / Suito-T

### Takeaway
All three trainer families expose standard FTMS and ANT+ FE-C, so a route simulator can drive them without proprietary code; the Zwift protocol is only needed for virtual shifting on a Zwift Cog, and it has been reverse-engineered and published as protobuf definitions in GPL-licensed qdomyos-zwift. Max simulated grade is 16 % (Zwift Hub, Kickr Core) and 15 % (Suito / Suito-T).

### Cited Findings

**Specs**
- Zwift Hub: ANT+ FE-C, ANT+ power, Bluetooth FTMS and Bluetooth power profiles; no speed/cadence profiles. One concurrent Bluetooth connection (Kickr Core: three). Max 16 % simulated grade, 1,800 W, claimed accuracy "< ±2.5 %", 4.7 kg flywheel. Described as "essentially a repackaged JetBlack VOLT V2". Review dated October 2022, with a May 2023 note that temperature compensation was added. — [DC Rainmaker Zwift Hub review](https://dcrainmaker.com/2022/10/zwift-trainer-review.html)
- Zwift Hub quirks from the same review: power read 15–20 W low until warm and a spin-down calibration at about 10 minutes was advised (pre-temperature-compensation firmware); ERG power smoothing cannot be turned off; ERG reached target in about 2 s. — [DC Rainmaker Zwift Hub review](https://dcrainmaker.com/2022/10/zwift-trainer-review.html)
- Kickr Core (Zwift One listing): max simulated grade 16 %, minimum −10 %, power accuracy ±2 %, max 1,800 W. Search summary. — [Wahoo Kickr Core Zwift One](https://au.wahoofitness.com/devices/kickr-core-zwift-one-buy)
- Kickr Core 2 keeps 1,800 W, ±2 % and 16 %. Search summary. — [BikeRadar Kickr Core 2 review](https://www.bikeradar.com/reviews/training/indoor-trainers/wahooo-kickr-core-2-review)
- Kickr Core firmware history: up to 3 Bluetooth connections added in v1.0.12 (September 2019); Bluetooth FTMS support added in v1.1.1 (June 2021); latest listed v1.5.36 (28 October 2024). Kickr Core 2 notes list firmware dated 29 April 2026. Search summary. — [Wahoo Kickr Core firmware notes](https://support.wahoofitness.com/hc/en-us/articles/360000217839); [Kickr Core 2 firmware notes](https://support.wahoofitness.com/hc/en-us/articles/28414095351826)
- Elite Suito-T: ANT+ FE-C, Bluetooth FTMS, plus power and speed/cadence profiles; gradients up to 15 %; accuracy ±2.5 %; 1,900 W at 40 km/h (some listings 2,900 W at 60 km/h); cadence is sensorless, estimated from speed variation. Search summary across several retailer/manufacturer pages. — [Cyclingnews Suito-T feature](https://www.cyclingnews.com/features/revolutionise-your-cycling-routine-elite-suito-t-smart-trainer); [road.cc Suito review](https://road.cc/content/review/270845-elite-suito-turbo-trainer)
- The Suito-T manual says the maximum simulatable slope depends on speed and rider weight. Search summary. — [Suito-T manual, slope section](https://manualslib.fr/manual/185249/Elite-Suito-T.html?page=39)
- One Elite spec sheet lists Bluetooth as "Zwift Protocol – after a firmware update, FTMS, Power and Speed&Cadence". Search summary; the wording is ambiguous about whether the firmware update adds Zwift Protocol or FTMS. — [Elite Suito-T sheet (403 on direct fetch)](https://s3-eu-west-1.amazonaws.com/com-elite-support/prod/products/5fce05d54163071e2b8339fe/sheets/accb550e-3bb2-4875-891f-534f273d6559/SUITO-T_EN.pdf)

**Suito quirks reported by users (all anecdotal, search summaries)**
- Trainer ignores gradient changes in free ride while ERG still works; in one case after calibrating in Elite's app, in another fixed by uninstalling the Elite app or moving to ANT+. — [Zwift forum](https://forums.zwift.com/t/elito-suito-no-resistance-uphill/510566); [Zwift forum](https://forums.zwift.com/t/problem-with-elite-suito/523646)
- Elite support traced one resistance fault to an overwritten wheel-circumference setting, fixed by reconnecting to Elite's own app. — [Zwift forum](https://forums.zwift.com/t/elite-suito-resistance-problems/283319)
- A Flux (now Auuki) user reported power jumping to about 500 W in slope mode on a Suito-T, cause unconfirmed. — [Flux discussion 167](https://www.github.com/dvmarinoff/Flux/discussions/167)

**Standard protocols vs Zwift protocol on Hub / Kickr Core**
- Wahoo: virtual shifting is available on Kickr Core, Kickr v6 and Kickr Move with Zwift Click or Play in the Zwift app; the Zwift Click's virtual shifting "only works with Zwift". ERG-only apps can be used with a Cog, while apps with virtual rides or races need a cassette. Search summary. — [Wahoo virtual shifting](https://support.wahoofitness.com/hc/en-us/articles/16865097915666); [Wahoo Kickr Core Zwift One FAQ](https://support.wahoofitness.com/hc/en-us/articles/16470181834642)
- Zwift describes "Zwift Protocol" as its own Bluetooth application protocol, first used for virtual shifting. Hub firmware 5.2 added a 10 Hz "race mode" and "Real Gear Ratio Auto Detection" from pedal cadence and flywheel speed. Zwift's virtual drivetrain has 24 gears spanning ratios 0.75 to 5.49. Search summary. — [Zwift Insider, Hub fw 5.2](https://zwiftinsider.com/hub-fw-5-2-2/)
- Rouvy added Zwift Click / Ride virtual shifting on 2025-02-12 by reverse-engineering the Zwift protocol; the app tells the trainer which of 24 gears to use. Rouvy noted manufacturers implement the protocol slightly differently. DC Rainmaker says Zwift originally committed to opening Cog connectivity to third parties and has "since tried to walk that back". — [DC Rainmaker, Rouvy virtual shifting](https://dcrainmaker.com/2025/02/rouvy-adds-zwift-cog-click-ride-virtual-shifting-battle-royale-begins.html)
- With a Cog fitted and no virtual shifting, mechanical shifting "creates a giant racket"; the Cog itself has no electronics. — [DC Rainmaker, Rouvy virtual shifting](https://dcrainmaker.com/2025/02/rouvy-adds-zwift-cog-click-ride-virtual-shifting-battle-royale-begins.html)

**Open-source reverse engineering of the Zwift protocol (read in source)**
- BLE UUIDs: service `00000001-19CA-4651-86E5-FA29DCDD09D1`; characteristics ASYNC `00000002-…`, SYNC_RX `00000003-…` (app writes here), SYNC_TX `00000004-…`, plus an unknown `00000006-…`. — [qdomyos-zwift zapBleUuids.h](https://github.com/cagnulein/qdomyos-zwift/blob/master/src/zwift_play/zapBleUuids.h)
- Trainer messages are a 1-byte command code followed by a protobuf body (not encrypted, unlike the Play controllers). Definitions:
  - `HubRequest` (prefix 0x00): `DataId`, where 0 asks for general info and 520 asks for the gear ratio.
  - `HubRidingData` (prefix 0x03): Power, Cadence, SpeedX100, HR, two unknowns.
  - `HubCommand` (prefix 0x04): field 3 `PowerTarget`, field 4 `SimulationParam`, field 5 `PhysicalParam`.
  - `SimulationParam`: Wind (m/s × 100), InclineX100, CWa (× 10000; comment says Zwift sends a constant 0.51 → 5100), Crr (× 100000; Zwift sends 0.004 → 400).
  - `PhysicalParam`: field 2 `GearRatioX10000`, field 4 `BikeWeightx100`, field 5 `RiderWeightx100`.
  — [qdomyos-zwift zwift_hub.proto](https://github.com/cagnulein/qdomyos-zwift/blob/master/src/android/src/main/proto/zwift_hub.proto)
- Command construction: byte 0x04 followed by a serialised `HubCommand` containing either `Simulation{InclineX100}` or `Physical{GearRatioX10000}`. — [qdomyos-zwift ZwiftHubBike.java](https://github.com/cagnulein/qdomyos-zwift/blob/master/src/android/src/ZwiftHubBike.java)
- Handshake: write ASCII `RideOn` followed by `02 01` (`52 69 64 65 4f 6e 02 01`) to the sync characteristic, then a fixed series of init frames. Riding data arrives on `00000002-…` with first byte 0x03. — [qdomyos-zwift ftmsbike.cpp](https://github.com/cagnulein/qdomyos-zwift/blob/master/src/devices/ftmsbike/ftmsbike.cpp)
- Gear command value: `10000 × (current_ratio / original_ratio) × (42/14)`, where original_ratio is the user's physical chainring/cog. A code comment records that gear commands do not take effect until an inclination command has been sent first (it sends 0.4 % as a primer). — [qdomyos-zwift ftmsbike.cpp](https://github.com/cagnulein/qdomyos-zwift/blob/master/src/devices/ftmsbike/ftmsbike.cpp)
- qdomyos-zwift is GPL-3.0 and was pushed on 2026-12-03. — [cagnulein/qdomyos-zwift](https://github.com/cagnulein/qdomyos-zwift)
- The Zwift Play / Click controllers use the same service with ASYNC / SYNC_TX / SYNC_RX characteristics, but their messages are encrypted protobuf; `ajchellew/zwiftplay` decodes them and credits Makinolo's blog for the encryption details. That repo has no licence file and was last pushed 2024-02-11. Search summary plus GitHub API. — [ajchellew/zwiftplay](https://github.com/ajchellew/zwiftplay)

**Wahoo proprietary protocol (legacy, read in source)**
- Wahoo trainers also expose a proprietary control characteristic `A026E005-0A7D-4AB3-97FA-F1500F9FEB8B` with unlock, set-sim-grade, set-sim-Crr, set-wheel-circumference, ERG (0x42) and resistance (0x40) commands. qdomyos-zwift implements virtual gears on it by changing wheel circumference. — [qdomyos-zwift wahookickrsnapbike.cpp](https://github.com/cagnulein/qdomyos-zwift/blob/master/src/devices/wahookickrsnapbike/wahookickrsnapbike.cpp)
- GoldenCheetah's Wahoo gradient command is opcode 0x46 with a uint16 LE value of `(grade/100 + 1) × 32768`. — [GoldenCheetah BT40Device.cpp](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/Train/BT40Device.cpp)
- GoldenCheetah developers stated that for Wahoo trainers FTMS is used when available in place of the Wahoo-specific protocol. Search summary. — [golden-cheetah-users FTMS thread](https://groups.google.com/g/golden-cheetah-users/c/R4i9fwLzKuo)

**Other**
- Auuki contains an "OpenBikeControl" module with virtual gear shifting messages (button IDs for shiftUp, shiftDown, gearSet, chainringSet, cassetteSet). Read in source; I did not research what OpenBikeControl is or which hardware speaks it. — [Auuki virtual-gear-shifting.js](https://github.com/dvmarinoff/Auuki/blob/master/src/ble/obc/virtual-gear-shifting.js)

### Inferences
- With a normal cassette, all three trainers can be driven purely through FTMS 0x11; no proprietary code is required. The Zwift protocol only matters for a Kickr Core Zwift One / Hub One with a single Cog, where the rider cannot change gear mechanically.
- For Cog users there are two FOSS-compatible approaches: (a) speak the Zwift protocol and send `GearRatioX10000`, reusing the GPL protobuf definitions; or (b) stay on FTMS and emulate gears app-side by adding a gear-dependent offset to the grade sent (qdomyos-zwift does this for trainers without a gear concept: "i'm using the gears in the inclination"). Approach (b) is protocol-independent and also works on the Suito.
- Reusing the qdomyos-zwift `.proto` file makes the consuming project GPL-3.0-compatible only; re-deriving the message layout from the documented field numbers is a cleaner route for a differently licensed project. This is a licensing observation, not legal advice.
- The Hub's single Bluetooth connection means the simulator cannot share the trainer with a phone app at the same time; the Kickr Core's three connections allow it.
- The Suito's 15 % limit being speed- and weight-dependent implies the app should not assume a commanded steep grade is actually delivered at low flywheel speed; virtual speed must come from measured power, not from the commanded grade.

### Gaps
- No primary source confirms whether a Kickr Core on current "Zwift One" firmware behaves identically over FTMS to a stock Kickr Core. Wahoo's FAQ implies standard protocols remain (other apps work with a cassette), but I did not find an explicit statement.
- Makinolo's original write-up of the Hub protocol was not found by search; the proto comments in qdomyos-zwift are the only primary material read.
- Whether Zwift changed or locked the protocol in 2026 firmware is unknown; DC Rainmaker only speculated about that in February 2025.
- Zwift Ride (the frame) specifics were not researched beyond it using Click-style controllers on a Kickr Core.
- Suito (non-T) vs Suito-T firmware differences, minimum simulated grade, and whether FTMS on the Suito requires a firmware update remain unclear.
- The Elite spec sheet PDF returned HTTP 403, so Elite's own numbers come via search digests.

## 4. Linux Bluetooth options and reliability

### Takeaway
Native BlueZ-over-D-Bus bindings are the dependable route on Linux: `bleak` (Python) and `btleplug` (Rust) are both actively maintained in late 2026. Web Bluetooth in Chrome on Linux is still documented as "partially implemented and not supported" behind a flag, so a browser-only app cannot be called production-reliable on Linux.

### Cited Findings

**Web Bluetooth on Linux**
- The Web Bluetooth implementation-status page says: "Linux is partially implemented and not supported. The `chrome://flags/#enable-experimental-web-platform-features` flag must be enabled." It requires kernel 3.19+ and BlueZ 5.41+, and `bluetoothd -E` (experimental interfaces) for BlueZ below 5.43. The page is undated; fetched 2026-12-03. — [Web Bluetooth implementation status](https://raw.githubusercontent.com/whatwg/bluetooth/main/implementation-status.md)
- On that page the Linux column is blank for `watchAdvertisements()`, advertisement scanning, on-demand pairing, abortable hanging `connect()`, `getIncludedService()` and the Service Changed event; `getDevices()` / persistent permissions are flag-gated. — [Web Bluetooth implementation status](https://raw.githubusercontent.com/whatwg/bluetooth/main/implementation-status.md)
- Chrome's developer documentation likewise tells Linux users to enable `#experimental-web-platform-features`, requires a secure context (HTTPS) and a user gesture for `requestDevice`, recommends queuing GATT operations because parallel reads/writes may error, and notes GATT attributes are invalidated on disconnect. Undated page; fetched 2026-12-03. — [Chrome for Developers: Web Bluetooth](https://developer.chrome.com/docs/capabilities/bluetooth)
- The Chromium snap on Ubuntu needs its BlueZ interface connected manually for Web Bluetooth to work. Search summary. — [Launchpad bug 1887201](https://bugs.launchpad.net/ubuntu/+source/chromium-browser/+bug/1887201)
- A blink-dev "Intent to Ship" for making `BluetoothRemoteGATTServer` an EventTarget lists Linux among the platforms "wherever Web Bluetooth is available". Search summary; it does not say the flag was removed. — [blink-dev thread](https://groups.google.com/a/chromium.org/d/msgid/blink-dev/CAFUtAY-9i55BjjC16jTGhCivg1vRcFhaEnSmw3O1MXGgGwmo%3Dg%40mail.gmail.com)
- Auuki, a full FTMS trainer app, is built on Web Bluetooth (`src/ble/web-ble.js`) and uses WebUSB / Web Serial for ANT+. AGPL-3.0, pushed 2026-12-01. — [dvmarinoff/Auuki](https://github.com/dvmarinoff/Auuki)

**Native libraries**
- `bleak` (Python, MIT): version 3.1.0 in the development branch, last push 2026-11-21; its Linux backend depends on `dbus-fast>=4.0.0`. — [hbldh/bleak](https://github.com/hbldh/bleak)
- `btleplug` (Rust, licence "MIT/Apache-2.0/BSD-3-Clause"): version 0.13.5, last push 2026-10-10; Linux backend uses `bluez-async` 0.9.0. — [deviceplug/btleplug Cargo.toml](https://github.com/deviceplug/btleplug/blob/master/Cargo.toml)
- A btleplug Linux caveat: BlueZ merges discovery filters across all D-Bus clients, so scan filters behave differently from other platforms. Search summary. — [btleplug README on docs.rs](https://docs.rs/crate/btleplug/0.12.0/source/README.md)
- `@abandonware/noble` (Node, MIT) was last pushed 2025-02-09. `@stoprocent/noble` (MIT) was pushed 2026-11-10 and advertises a D-Bus binding for Linux desktops. — [abandonware/noble](https://github.com/abandonware/noble); [stoprocent/noble](https://github.com/stoprocent/noble); [socket.dev package page](https://socket.dev/npm/package/@stoprocent/noble/overview/2.6.5)
- `thegecko/webbluetooth` (Node implementation of the Web Bluetooth API, MIT) was pushed 2026-11-30. — [thegecko/webbluetooth](https://github.com/thegecko/webbluetooth)
- Qt Bluetooth (`QLowEnergyService`, `QBluetoothUuid`) is what both GoldenCheetah and qdomyos-zwift use for BLE, and both ship on Linux. — [GoldenCheetah BT40Device.cpp](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/Train/BT40Device.cpp); [qdomyos-zwift ftmsbike.cpp](https://github.com/cagnulein/qdomyos-zwift/blob/master/src/devices/ftmsbike/ftmsbike.cpp)

**BlueZ itself**
- BlueZ 5.86 was reported as the current stable release (February 2026). There are individual user reports of regressions between BlueZ versions (headphones disconnecting on 5.84 but not 5.80) and of `bluetoothd` crashes. Search summaries; single reports, not systematic data. — [fosslinux guide](https://www.fosslinux.com/158534/linux-bluetooth-setup-troubleshooting.htm); [Fedora discussion](https://discussion.fedoraproject.org/t/soundcore-life-q30-bluetooth-headphones-disconnect-after-34s/201492); [Red Hat bug 2422110](https://bugzilla.redhat.com/show_bug.cgi?id=2422110)

### Inferences
- Electron bundles Chromium, so Electron's Web Bluetooth on Linux inherits the "partially implemented, flag required" status; an Electron app can set the flag itself via a command-line switch, which removes the user-facing step but not the underlying limitations. Not verified against Electron documentation.
- For Tauri, WebKitGTK has no Web Bluetooth, so BLE must be done in the Rust backend with `btleplug` (directly or via a plugin) and bridged to the UI. The plugin repo I probed by name returned 404, so I have no verified plugin to recommend.
- The lowest-risk architectures for Linux are therefore: Python + `bleak`, Rust + `btleplug` (optionally under Tauri), or Qt/C++ with Qt Bluetooth. A Node stack is viable with `@stoprocent/noble` or `thegecko/webbluetooth`, but `@abandonware/noble` looks stale.
- A web app in the Auuki style remains attractive for zero-install, but on Linux it requires users to flip a Chrome flag and loses device persistence and reconnect conveniences; it should be offered as a secondary target, not the primary one.
- Whatever the binding, the app should serialise GATT operations and re-discover characteristics after every reconnect (both called out for Web Bluetooth and equally true for BlueZ).

### Gaps
- I could not confirm the Web Bluetooth Linux status against a dated 2026 source (chromestatus or the Chromium tracker); both documents read are undated and may lag the code.
- No fetched data on Electron or Tauri BLE specifics, on Firefox (no Web Bluetooth, from memory), or on Qt 6 Bluetooth's BlueZ backend behaviour.
- No comparative reliability measurements between bleak / btleplug / noble exist in what I found; the assessment rests on maintenance activity and architecture.
- `btleplug` 0.13.5 came from the repo's Cargo.toml while the search digest saw 0.12.0 on docs.rs; I did not check which is the latest published crate.

## 5. Reusable open-source implementations and licences

### Takeaway
Permissively licensed building blocks exist for Python (pycycling, openant) and Node (incyclist-devices, incyclist-ant-plus); the most complete references for trainer quirks and the Zwift protocol (qdomyos-zwift, GoldenCheetah, Auuki) are GPL/AGPL and constrain the licence of anything that copies their code.

### Cited Findings
Licence and last-push date from the GitHub API on 2026-12-03 unless noted.

| Project | Language / stack | Licence | Last push | What is reusable |
|---|---|---|---|---|
| [pycycling](https://github.com/zacharyedwardbull/pycycling) | Python on `bleak` | MIT | 2025-01-25 | Full FTMS client: `request_control()`, `set_simulation_parameters(wind, grade, crr, cw)`, `set_target_power()`, `set_target_resistance_level()`, range/feature reads, Indoor Bike Data parser |
| [qdomyos-zwift](https://github.com/cagnulein/qdomyos-zwift) | C++/Qt (+ Java/Swift) | GPL-3.0 | 2026-12-03 | FTMS with many per-device workarounds (`src/devices/ftmsbike/`), Wahoo protocol (`src/devices/wahookickrsnapbike/`), Zwift Hub protobuf (`src/android/src/main/proto/zwift_hub.proto`), Zwift Play/Click (`src/zwift_play/`) |
| [Auuki](https://github.com/dvmarinoff/Auuki) (formerly Flux) | JavaScript, Web Bluetooth / WebUSB | AGPL-3.0 | 2026-12-01 | `src/ble/ftms/` (control point, indoor bike data, ranges), `src/ble/fec/` (FE-C over BLE), `src/ble/wcps/` (Wahoo), `src/ant/` (ANT+ FE-C), `src/physics.js`, `src/course.js` |
| [GoldenCheetah](https://github.com/GoldenCheetah/GoldenCheetah) | C++/Qt | GPL-3.0 | 2026-12-03 | `src/Train/BT40Device.cpp` (FTMS, Wahoo, Tacx FE-C-over-BLE), `src/ANT/ANTMessage.cpp` + `ANT.h` (FE-C pages), `src/Train/BicycleSim.cpp` (physics with inertia) |
| [incyclist-devices](https://github.com/incyclist/devices) | TypeScript/Node | MIT | 2026-12-02 | Device abstraction used by the Incyclist app (ANT+ and BLE trainers) |
| [incyclist-ant-plus](https://github.com/incyclist/ant-plus) | TypeScript/Node | MIT | 2026-12-01 | ANT+ stick driver and profiles, fork of Loghorn/ant-plus |
| [openant](https://github.com/Tigge/openant) | Python | MIT | 2026-11-09 | ANT base, ANT+ device profiles, udev rule installer |
| [gymnasticon](https://github.com/ptx2/gymnasticon) | Node | MIT | 2022-09-08 | Bridges proprietary bikes to BLE power/cadence; unmaintained |
| [ajchellew/zwiftplay](https://github.com/ajchellew/zwiftplay) | Kotlin / .NET | none declared | 2024-02-11 | Decoding of encrypted Zwift Play controller messages |
| [Berg0162/DirCon](https://github.com/Berg0162/DirCon) | — | GPL-3.0 | 2026-07-21 | Appeared in search for Zwift/Wahoo protocol work; not examined |

- pycycling's method list and its use of `bleak` client calls were read in source. — [pycycling fitness_machine_service.py](https://github.com/zacharyedwardbull/pycycling/blob/master/pycycling/fitness_machine_service.py)
- Other `incyclist` org repos (`services`, `web-ui`, `mobile`) are MIT; `incyclist/desktop` declares no licence via the API. — [incyclist on GitHub](https://github.com/incyclist)
- The `ble-ftms` npm package is ISC-licensed. Search summary; not examined. — [ble-ftms on npm](https://npmjs.com/package/ble-ftms)
- QZ (qdomyos-zwift) is described by DC Rainmaker as an independent open-source app supporting virtual gearing with Zwift, Rouvy, MyWhoosh and TrainingPeaks in a middleman configuration. — [DC Rainmaker, Rouvy virtual shifting](https://dcrainmaker.com/2025/02/rouvy-adds-zwift-cog-click-ride-virtual-shifting-battle-royale-begins.html)

### Inferences
- For a permissively licensed Python project, pycycling + bleak + openant covers both radios; pycycling has had no push since January 2025, so it may need vendoring or patching against bleak 3.x.
- For a TypeScript/Electron project, incyclist-devices is the only actively maintained MIT library that already unifies FTMS and FE-C; it is the nearest thing to a drop-in device layer.
- If the project itself is GPL-3.0, qdomyos-zwift and GoldenCheetah code can be reused directly, including the Zwift Hub proto. AGPL-3.0 Auuki code can be combined into a GPL-3.0 work only under AGPL terms for the combined whole.
- An unlicensed repo (zwiftplay) grants no reuse rights; use it as documentation only.

### Gaps
- I did not read incyclist-devices source (my tree query hit the wrong branch name), so its FTMS/FE-C feature coverage and its Linux BLE binding are unverified.
- gymnasticon's FTMS relevance is low (it emits power/cadence, it does not control trainers); included only because it was named.
- No check of whether pycycling works unchanged with bleak 3.x.

## 6. Physics model: power equation, virtual speed, defaults, trainer difficulty, sim vs app-side

### Takeaway
Use the standard three-force model (gravity, rolling, aero) with drivetrain loss and a kinetic-energy term, integrate speed from measured power each tick, and let the trainer compute resistance by sending grade in sim mode. Keep app-side physics for virtual speed only; scale the grade sent to the trainer with a "difficulty" factor without changing the physics used for speed, as Zwift does.

### Cited Findings

**Equations**
- Forces: `F_gravity = 9.8067 · W · sin(arctan(G/100))`, `F_rolling = 9.8067 · W · Crr · cos(arctan(G/100))`, `F_drag = 0.5 · Cd·A · ρ · (V_ground + V_headwind)²`. Wheel power = ΣF · V_ground; leg power = wheel power / (1 − drivetrain loss). Drivetrain loss is "usually around 2 %" for a clean drivetrain. — [gribble.org power vs speed](https://www.gribble.org/cycling/power_v_speed.html)
- Steady-state speed from power is the root of a cubic `aV³ + bV² + cV + d = 0` with `a = 0.5·CdA·ρ`, `b = V_hw·CdA·ρ`, `c = 9.8067·W·(sin + Crr·cos) + 0.5·CdA·ρ·V_hw²`, `d = −(1 − loss)·P`, solved analytically by Cardano's method with the trigonometric form when the discriminant is negative (e.g. on descents). — [gribble.org power vs speed](https://www.gribble.org/cycling/power_v_speed.html)
- Auuki implements the same cubic (its own `Qubic` solver) and adds optional terms: acceleration `(mass + wheel_inertia_mass) · a`, spoke drag, bearing loss and speed-dependent rolling resistance. It uses `cosβ = 1/√(s²+1)`, `sinβ = s·cosβ` with slope as a fraction. Read in source. — [Auuki physics.js](https://github.com/dvmarinoff/Auuki/blob/master/src/physics.js)
- GoldenCheetah's `WattsForV`: `P = Cm · v · (CdA·ρ/2 · (v+W)² + g·m·(Crr·cosβ + sinβ) + v·CrVn)` with a dynamic rolling term `CrV = 0.1` scaled by slope, air density computed from altitude and temperature, and wind fixed at 0. Read in source. — [GoldenCheetah BicycleSim.cpp](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/Train/BicycleSim.cpp)

**Inertia and integration**
- GoldenCheetah tracks kinetic energy with an effective mass `KEMass = total mass + equivalent mass of wheel rotational inertia` (computed from rim, tyre and spoke masses), converts between speed and kinetic energy with `KE = ½·KEMass·v²`, and advances speed with a numerical integrator (`Integrator.h`) between motion states. Read in source. — [GoldenCheetah BicycleSim.cpp](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/Train/BicycleSim.cpp); [BicycleSim.h](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/Train/BicycleSim.h)
- Auuki's wheel-inertia option uses a wheel moment of inertia of 0.14 kg·m². Read in source. — [Auuki physics.js](https://github.com/dvmarinoff/Auuki/blob/master/src/physics.js)

**Default parameters seen in code**
- Auuki model defaults: mass 85 kg, Crr 0.004, CdA 0.4 m², ρ 1.275 kg/m³, drivetrain loss 0.02, g 9.80665. — [Auuki physics.js](https://github.com/dvmarinoff/Auuki/blob/master/src/physics.js)
- GoldenCheetah defaults: Crr 0.004, Cd 0.9955, frontal area 0.5 m² (so CdA ≈ 0.498), powertrain coefficient 1.0, temperature 293.15 K. Its BLE device layer separately defaults rolling resistance to 0.0033 and wind speed to 0. — [GoldenCheetah BicycleSim.h](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/Train/BicycleSim.h); [BT40Device.cpp](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/Train/BT40Device.cpp)
- Zwift sends Crr 0.004 and wind coefficient 0.51 to trainers, with wind 0. — [qdomyos-zwift zwift_hub.proto comments](https://github.com/cagnulein/qdomyos-zwift/blob/master/src/android/src/main/proto/zwift_hub.proto); [golden-cheetah-users log](https://groups.google.com/g/golden-cheetah-users/c/NSNTfQMZcfg)

**Trainer difficulty and downhills**
- Zwift's Trainer Difficulty scales the gradient sent to the trainer: 100 % sends the on-screen grade, the default 50 % sends half. It changes feel and gearing only; it does not change in-game speed or the power needed for a stretch of road. Search summary. — [Zwift Insider, Trainer Difficulty](https://zwiftinsider.com/using-the-trainer-difficulty-setting-in-zwift)
- On descents Zwift first halves the gradient and then applies Trainer Difficulty, so at the default a −10 % road sends −2.5 %; "flattens the climbs by 50 % and the descents by 75 %". Search summary; one January 2025 Zwift forum post describes descents as only halved. — [Zwift Insider, descents](https://zwiftinsider.com/?p=51605); contradicted in part by [Zwift forum](https://forums.zwift.com/t/trainer-difficulty-question/646645)
- Kickr Core's minimum simulated grade is −10 %. Search summary. — [Wahoo Kickr Core Zwift One](https://au.wahoofitness.com/devices/kickr-core-zwift-one-buy)
- Auuki clamps the FTMS grade it sends to ±40 %. — [Auuki control-point.js](https://github.com/dvmarinoff/Auuki/blob/master/src/ble/ftms/control-point.js)

**Sim mode vs app-side resistance**
- GoldenCheetah, on connect, pushes rider characteristics (weight, rolling resistance, wind resistance) and wind speed, then either a load (ERG) or a gradient (slope mode), leaving the force calculation to the trainer. — [GoldenCheetah BT40Device.cpp](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/Train/BT40Device.cpp)
- In the Zwift protocol the trainer is told rider and bike weight and gear ratio explicitly (`PhysicalParam`), alongside grade, CWa and Crr. — [qdomyos-zwift zwift_hub.proto](https://github.com/cagnulein/qdomyos-zwift/blob/master/src/android/src/main/proto/zwift_hub.proto)
- qdomyos-zwift emulates gears on trainers without a gear concept by adding a gear offset to the grade it sends. — [qdomyos-zwift ftmsbike.cpp](https://github.com/cagnulein/qdomyos-zwift/blob/master/src/devices/ftmsbike/ftmsbike.cpp)

### Inferences
- Recommended per-tick update (dt of 0.25–1 s, on each power sample): `F_res = m·g·(sinβ + Crr·cosβ) + ½·ρ·CdA·(v+v_wind)²`; `a = (P·(1−loss)/max(v, v_min) − F_res) / m_eff`; `v ← max(0, v + a·dt)`; `distance ← distance + v·dt`. Use `m_eff = m + I_wheels/r²` (a few hundred grams) and a floor `v_min` of about 1 m/s in the division to avoid a singularity at standstill. This is the same energy balance GoldenCheetah integrates; the explicit formula is mine.
- The steady-state cubic (gribble / Auuki) is useful for previews and ride-time estimates, but for live simulation the integrated form gives coasting over crests and realistic acceleration, which the steady-state solve cannot.
- Reasonable neutral defaults for a road rider on the hoods, bracketed by the code bases above: Crr 0.004, CdA 0.32–0.40 m², ρ 1.225 kg/m³ at sea level 15 °C (optionally reduced with route altitude as GoldenCheetah does), drivetrain loss 2–3 %, bike 9 kg. The ρ = 1.225 figure and the CdA range are my recollection, not from a fetched source.
- FTMS 0x11 has no field for rider mass. The trainer therefore uses an internal default or a previously stored weight when turning grade into force, so the resistance felt for a given grade is not under the app's control; this is another reason virtual speed must be computed app-side from measured power. Where the mass matters (e.g. light or heavy riders), the app can compensate by scaling the grade sent by `m_rider_total / m_assumed`. This is reasoning, not a sourced fact.
- Prefer sim mode (send grade) over app-computed resistance levels: FTMS resistance level (0x04) is unitless and device-specific, while grade is portable and lets the trainer's fast inner loop respond to wheel speed. App-side target power (0x05) derived from the physics model would turn the ride into ERG mode, removing the natural gear/cadence feel, so reserve it for workouts.
- Implement "reality scaling" exactly as Zwift does: `grade_sent = clamp(k · grade_route, min, max)` with a user factor k (default 0.5–1.0) and optionally a smaller factor for negative grades, while the speed model always uses the true route grade. Clamp to the trainer's limits (+16 % / −10 % Kickr Core, +16 % Hub, +15 % Suito) and tell the user when the route exceeds them.
- On descents the trainer cannot drive the wheel (none of these three is motorised), so negative grades simply reduce resistance toward the floor; virtual speed keeps rising from gravity in the app model. A speed cap or braking model for steep descents and corners is a design choice the app must make.

### Gaps
- Martin et al. (1998) was not fetched; the model's validation figures and its wheel-bearing and kinetic-energy terms are not cited here. gribble.org's default input values were not present in the fetched text.
- No fetched source documents how Rouvy, FulGaz or Zwift compute virtual speed internally, or what rider mass FTMS trainers assume in sim mode.
- Minimum simulated grade for the Zwift Hub and Suito was not found.
- No source on braking/cornering models or descent speed caps in existing apps.

## 7. GPX processing: parsing, distance, elevation smoothing, gradient, DEM correction, look-ahead

### Takeaway
Raw GPX elevation is too noisy to differentiate directly; the workable pipeline is cumulative distance → resample to a fixed step → smooth elevation → compute and clamp gradient → limit the rate of gradient change. Existing trainer-oriented tools do exactly this with a moving average, a slope range clamp and a slope-change limit. I found little authoritative, cycling-specific guidance on filter parameters, so several recommendations below are inferences.

### Cited Findings
- `brenzy/gpx-smoother` (MIT) was written by a Tacx trainer user because the trainer's own tools left many spikes. It offers: "Smooth" (box / moving-average over N points), "Set Range" (clamp slope to a min and max grade, the author's most-used option), "Flatten" (cap the change in slope between adjacent points) and "Elevate" (fill elevation from the Google Maps Elevation Service for routes without it). — [brenzy/gpx-smoother](https://github.com/brenzy/gpx-smoother)
- Summing elevation change over every raw sample inflates climbing totals (one user saw about three times Strava's figure) because positive noise accumulates. Search summary. — [Singletrack forum](https://singletrackworld.com/forum/off-topic/smoothing-elevation-data-and-calculating-accumulated-elev)
- Consumer GPS altitude can swing by around 10 m over a couple of metres of travel. Search summary. — [phpGPX discussion 55](https://www.github.com/Sibyx/phpGPX/discussions/55)
- Savitzky-Golay with a cubic polynomial and a hand-tuned frame length is used for GPS altitude, and a median filter is suggested for isolated spikes because it alters only the spike points. Search summary. — [MathWorks Answers](https://in.mathworks.com/matlabcentral/answers/2175632-filtering-noisy-gps-altitude)
- A five-point moving average is used by one GPX editor to remove barometric noise; gradient there is elevation change over distance × 100. Search summary. — [GPX editor write-up](https://blog.gopenai.com/gpx-master-pro-55f4103f013e)
- DEM data has its own noise: an ASTER DEM processing patent notes low-slope terrain (about 5° or less) is prone to spike noise and applies more smoothing passes there. Search summary. — [USPTO patent 9639980](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/9639980)
- Auuki's course handling pre-computes a simplified list of points/segments each with a `distance` and `slope`, tracks ridden distance modulo course length, and dispatches a new slope target only when the rider crosses into the next segment. Read in source (partial). — [Auuki course.js](https://github.com/dvmarinoff/Auuki/blob/master/src/course.js)
- GoldenCheetah only re-sends gradient when it differs from the previous value on Wahoo devices, noting gradient changes are slow on some hardware. — [GoldenCheetah BT40Device.cpp](https://github.com/GoldenCheetah/GoldenCheetah/blob/master/src/Train/BT40Device.cpp)
- Zwift Hub firmware 5.2 added a 10 Hz data mode, and DC Rainmaker measured about 2 s for the Hub to reach an ERG target. — [Zwift Insider, Hub fw 5.2](https://zwiftinsider.com/hub-fw-5-2-2/); [DC Rainmaker Zwift Hub review](https://dcrainmaker.com/2022/10/zwift-trainer-review.html)

### Inferences
(These are engineering recommendations from general knowledge; none is backed by a fetched source.)
- Parsing: GPX is plain XML (`trk/trkseg/trkpt` with `lat`, `lon`, `ele`); any XML parser or a library such as `gpxpy` (Python) is sufficient. Also accept `rte/rtept` files, which often lack elevation.
- Distance: haversine with a mean Earth radius is accurate to well under 0.5 % over the few-metre spacing of track points, which is good enough; geodesic (WGS-84) libraries remove that error at trivial cost. Drop duplicate or near-stationary points (spacing under about 1 m) before computing gradient, since tiny distances amplify elevation noise.
- Suggested pipeline:
  1. Compute cumulative horizontal distance.
  2. Remove elevation spikes with a short median filter.
  3. Resample elevation to a fixed distance step (5–10 m) by linear interpolation.
  4. Smooth in the distance domain. A moving average or Savitzky-Golay window of roughly 50–150 m is a sensible starting range; a Kalman/RTS smoother is an option but needs noise parameters that are hard to justify per file.
  5. Gradient = Δelevation / Δdistance over a central difference spanning at least 20–30 m.
  6. Clamp gradient to a plausible road range (e.g. ±20–25 %) and then to the trainer's limits at send time.
  7. Limit the gradient slew rate (the "Flatten" idea) so the trainer is not asked for step changes.
- Filter in distance, not time or sample index: recorded files have uneven point spacing, and planned routes have no timestamps.
- DEM correction is worth offering as an option: GPS-derived elevation from phones is the noisiest; barometric recordings are smooth but drift; planner-generated routes already use DEM. Free DEM sources usable offline include SRTM and Copernicus GLO-30 (about 30 m posting); they mis-handle bridges, tunnels and steep valley sides, so DEM-replaced profiles still need the smoothing step. Self-hostable or free elevation APIs (e.g. Open-Elevation, OpenTopoData) avoid the proprietary Google service that gpx-smoother uses. I did not verify the current availability or terms of any of these services.
- Look-ahead: trainers take on the order of 1–3 s to realise a resistance change (the Hub's roughly 2 s ERG settle time is the only measured figure I have). Sending the grade for the position about 1–2 s ahead (`distance + v × 1.5 s`, i.e. 10–15 m at 30 km/h) aligns the felt change with the video or map position. Combine this with sending only on change (threshold about 0.1–0.2 %) and at most about 1 Hz.
- Keep two profiles: the smoothed "true" grade for the speed model and on-screen display, and the scaled/clamped/slew-limited grade for the trainer.

### Gaps
- No authoritative source found for Savitzky-Golay or moving-average window sizes specific to cycling simulation, nor for how commercial apps (Rouvy, FulGaz, BKOOL) sequence smoothing and DEM correction.
- No source found for the recommended look-ahead time; the figure above is derived from one ERG response measurement and reasoning.
- DEM sources, their resolution, licences and API availability in 2026 were not researched.
- Kalman-filter approaches to GPX elevation were named in the brief but no concrete implementation or parameters were found.
- Auuki's `pointsSimplified` generation (how it simplifies and smooths the course) was not read.
