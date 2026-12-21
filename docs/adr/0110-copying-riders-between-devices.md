# ADR 0110 — Copying a rider between devices

- Status: accepted
- Date: 2026-12-20

## Context

Riders use velo^orbit on several devices and want the same profile and bikes on each (R423).
Syncing the data folder (R30, ADR 0002) does that for everything, but needs a sync app and
some care. Exporting and importing a file means carrying it over each time. A QR code
needs a camera on the receiving device, which most computers lack or cannot point at a screen, a
camera permission and a scanner; the phone remote's code (ADR 0019) works because a phone's own
camera app opens a web page.

## Decision

The devices talk directly over the local network, while the rider has the page open on both.

- **Finding.** `orqwa_net::nearby` broadcasts a small packet to UDP port 47423 every two seconds:
  a name, a port and the fingerprint of a certificate made for this opening of the page. Devices
  answer straight to the sender, so finding works if either hears the other's broadcast. Only
  private and link-local addresses count. No mDNS: it would need a dependency and, on
  Android, a multicast lock.
- **Connecting.** QUIC with the pinned certificates of group rides (ADR 0035), under a protocol
  name of its own. Nobody can read or change what passes.
- **Six digits.** The broadcast is not authenticated, so the rider compares digits made from both
  certificates and a random number from each side. The device called commits to its number (SHA-256)
  before it hears the caller's; without that, a device in between could search for a
  certificate or number that gives both screens the same digits. With it, one attempt in a million
  succeeds. A device answers at most ten callers until the rider confirms one, so nobody can try
  over and over within one opening of the page. A confirmation names its digits, so a late press
  never confirms the next connection. Messages pass only once both sides confirmed.
- **What is sent.** `orqwa_storage::rider_copy` reads the rider's files into a JSON copy with a
  format number. Values received are brought into the ranges the forms allow. Account sign-ins are
  secrets and stay; so do devices and trainers, whose Bluetooth identifiers macOS makes up per
  computer.
- **Who changes what.** Each device sends its setup once paired, and compares the other's with its
  own. Only the device in the rider's hands writes, and only its own files. "Send" asks the other
  device to show the choice, which stays there when the sender's page is closed.
- **Bikes go by name.** Every device numbers its own (`bike-1`, …), so identifiers say nothing
  between devices. A bike renamed on one device is therefore a new one on the other.
- **Undo** is kept in memory until the page closes: a copy on disk would undo later changes too.

## Consequences

- No new dependency, server or permission.
- Guest networks that keep devices apart, and firewalls on both devices, prevent it. With one
  firewall in the way, connecting from the device behind it works.
- A change to the copy's meaning raises `rider_copy::FORMAT`; an older release then asks to be
  updated. Fields it does not know are ignored.
- Rides and courses still need folder sync.
