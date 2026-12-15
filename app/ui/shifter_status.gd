class_name ShifterStatus
extends RefCounted
## How a connected shifter is doing by its sides (R407), for the Devices page: whether it works
## whole, what keeps it from that, and the warning for one whose left side Zwift locks. The core
## tells each side as "off", "checking", "locked" or "working".

# i18n-begin
## What keeps a connected shifter from working whole (R407), by what its sides tell.
const LIMITS: Dictionary[String, String] = {
	"left_locked": "Left shifter locked by Zwift",
	"left_checking": "Left shifter: no button reports",
	"left_off": "Left shifter not connected",
	"right_off": "Right shifter not connected",
	"locked": "Locked by Zwift",
	"checking": "No button reports yet",
}
## Under the drawing of a shifter whose left side Zwift locks (R407), whichever it is.
const LOCK_NOTE: String = "Left shifter locked by Zwift."
## How such a shifter shifts meanwhile, by the core's name for it; one not listed has the note
## alone.
const LOCK_NOTES: Dictionary[String, String] = {
	"zwift_ride":
	"Set the bike to Synchronized shifting (Profile) to shift with the right shifter only.",
	"zwift_click_v2": "+ shifts up, B shifts down.",
}
## The shifter's firmware version beside its state (R407).
const FIRMWARE: String = "Firmware %s"
# i18n-end

## The sides as last told: "left" and "right"; empty until told.
var _sides: Dictionary[String, String] = {}
## Whether Zwift locks the shifter's left side, by its model and firmware.
var _locks: bool = false


## Takes in the shifter's `reading` as the core gives it (`side_left`, `side_right`, `locks`),
## or an empty one once it is not connected; whether that changed anything.
func take(reading: Dictionary) -> bool:
	var sides: Dictionary[String, String] = {}
	for side: String in ["left", "right"]:
		if reading.get("side_" + side) != null:
			sides[side] = reading["side_" + side]
	var locks: bool = reading.get("locks", false)
	var changed: bool = sides != _sides or locks != _locks
	_sides = sides
	_locks = locks
	return changed


## Whether both sides work, as far as told.
func whole() -> bool:
	return state(_sides) == "connected"


## The state to show for the connected shifter ([method state]).
func shown_state() -> String:
	return state(_sides)


## What keeps it from working whole ([method limit]).
func shown_limit() -> String:
	return limit(_sides)


## The warning under the drawing of the shifter `model`; empty unless Zwift locks it.
func note(model: String) -> String:
	return lock_note(model) if _locks else ""


## The model (the core's name) of a shifter listed as `shifter_name` that the scan has not
## found yet: by its name where that tells (R407), else a Di2, whose name is its derailleur's.
static func model_named(shifter_name: String) -> String:
	var named: String = OrqwaApp.shifter_model_named(shifter_name)
	return named if not named.is_empty() else ButtonDialog.DI2


## The warning under the drawing of a shifter `model` (the core's name) whose left side Zwift
## locks (R407): that it does, and how that shifter shifts meanwhile, where known.
static func lock_note(model: String) -> String:
	var note: String = TranslationServer.translate(LOCK_NOTE)
	if LOCK_NOTES.has(model):
		note += " " + TranslationServer.translate(LOCK_NOTES[model])
	return note


## How a connected shifter whose `sides` tell "left" and "right" is doing (R407): "connected"
## while both work, or while it has not told; "locked" while Zwift locks a side; else "limited".
static func state(sides: Dictionary[String, String]) -> String:
	var left: String = sides.get("left", "working")
	var right: String = sides.get("right", "working")
	if left == "working" and right == "working":
		return "connected"
	return "locked" if "locked" in [left, right] else "limited"


## What keeps such a shifter from working whole, as a key of [constant LIMITS]; empty
## while both sides work. The right side working, the left's trouble is named with the way to
## shift meanwhile; neither working, the trouble alone.
static func limit(sides: Dictionary[String, String]) -> String:
	var left: String = sides.get("left", "working")
	var right: String = sides.get("right", "working")
	if left == "working":
		return "" if right == "working" else "right_off"
	if right == "working":
		return "left_" + left
	return "locked" if "locked" in [left, right] else "checking"
