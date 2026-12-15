class_name ButtonDialog
extends AcceptDialog
## What a shifter's buttons do (#139, R75, R77, R337), in a dialog: the phone remote's ten,
## opened from the pen on its page under Devices (#228). The names of the shifters, their
## buttons, presses and actions are kept here for [ButtonMapping], which a shifter's page shows
## beside its drawing: a Di2's four D-Fly channels, a Zwift Click's + and −, a Click v2's ten, a
## Zwift Ride's sixteen.

## The kinds of press, in the core's order.
# i18n-begin
const PRESSES: Array[String] = ["Press", "Hold", "Double press"]
## A Zwift Click's buttons (R75), in the core's numbering (1 and 2).
const CLICK_BUTTONS: Array[String] = ["Plus (+)", "Minus (−)"]
## A Zwift Click v2's buttons (R77), in the core's numbering: + and − first, as a Click's, then
## the right pod's letters and the left pod's arrows.
const CLICK_V2_BUTTONS: Array[String] = [
	"Plus (+)",
	"Minus (−)",
	"Y (right pod)",
	"Z (right pod)",
	"A (right pod)",
	"B (right pod)",
	"Up (left pod)",
	"Down (left pod)",
	"Left (left pod)",
	"Right (left pod)",
]
## The Zwift Ride's controllers' buttons (R337), in the core's numbering: the Click v2's, then
## the shift-down paddles, the drop buttons at the levers' tips and the two levers Zwift
## steers and brakes with (R407).
const RIDE_BUTTONS: Array[String] = [
	"Right shift up",
	"Left shift up",
	"Y (right)",
	"Z (right)",
	"A (right)",
	"B (right)",
	"Up (left)",
	"Down (left)",
	"Left (left)",
	"Right (left)",
	"Right shift down",
	"Left shift down",
	"Right drop button (RB)",
	"Left drop button (LB)",
	"Right lever (ZR)",
	"Left lever (ZL)",
]
## How the shifter's page groups a pair's buttons (R407): by the half they are on, so a
## rider finds a lever's two directions together, shifting first. Each row is a button in the
## core's numbering, counted from 0, and its name on that half.
const RIDE_GROUPS: Array[Dictionary] = [
	{
		"heading": "Right shifter",
		"rows":
		[
			[0, "Shift up"],
			[10, "Shift down"],
			[12, "Drop button (RB)"],
			[14, "Lever (ZR)"],
			[2, "Y"],
			[3, "Z"],
			[4, "A"],
			[5, "B"]
		],
	},
	{
		"heading": "Left shifter",
		"rows":
		[
			[1, "Shift up"],
			[11, "Shift down"],
			[13, "Drop button (LB)"],
			[15, "Lever (ZL)"],
			[6, "Up"],
			[7, "Down"],
			[8, "Left"],
			[9, "Right"]
		],
	},
]
const CLICK_V2_GROUPS: Array[Dictionary] = [
	{"heading": "Right pod", "rows": [[0, "Plus (+)"], [2, "Y"], [3, "Z"], [4, "A"], [5, "B"]]},
	{
		"heading": "Left pod",
		"rows": [[1, "Minus (−)"], [6, "Up"], [7, "Down"], [8, "Left"], [9, "Right"]],
	},
]
## The phone remote's buttons (#228), in the core's numbering: the two big ones, then the
## grid below them row by row.
const PHONE_BUTTONS: Array[String] = [
	"Big button 1",
	"Big button 2",
	"Row 1, left",
	"Row 1, right",
	"Row 2, left",
	"Row 2, right",
	"Row 3, left",
	"Row 3, right",
	"Row 4, left",
	"Row 4, right",
]
## What a shifter's buttons can be given (#139), by the core's name for each action.
const ACTION_LABELS: Dictionary[String, String] = {
	"shift_up": "Shift up",
	"shift_down": "Shift down",
	"shift_up_two": "Shift up two gears",
	"shift_down_two": "Shift down two gears",
	"chainring_outer": "Outer chainring (harder)",
	"chainring_inner": "Inner chainring (easier)",
	"cog_larger": "Larger cog (easier)",
	"cog_smaller": "Smaller cog (harder)",
	"next_camera": "Next camera",
	"camera_left": "Camera round to the left",
	"camera_right": "Camera round to the right",
	"camera_nearer": "Camera nearer",
	"camera_further": "Camera further away",
	"overlay": "Overlay on / off",
	"play_pause": "Music: play / pause",
	"next_track": "Music: next track",
	"previous_track": "Music: previous track",
	"pause": "Pause / resume",
	"difficulty_up": "Trainer difficulty +10 %",
	"difficulty_down": "Trainer difficulty −10 %",
	"intensity_up": "Workout intensity +5 %",
	"intensity_down": "Workout intensity −5 %",
	"skip_step": "Workout: skip step",
	"finish_ride": "Finish ride & save",
}
# i18n-end
## A Di2's buttons are its four D-Fly channels.
const CHANNELS: int = 4
## The most buttons a shifter has, a Zwift Ride's sixteen: the rows built, shown as far as
## needed.
const BUTTON_ROWS: int = 16
## A Zwift Click, original or v2, and the Ride tell presses and holds apart, not double presses.
const CLICK_PRESSES: int = 2
## The core's names for the shifters.
const DI2: String = "di2"
const ZWIFT_CLICK: String = "zwift_click"
const ZWIFT_CLICK_V2: String = "zwift_click_v2"
const ZWIFT_RIDE: String = "zwift_ride"
const PHONE_REMOTE: String = "phone_remote"

## What the buttons do, scrolling in a small window.
var _mapping: ButtonMapping = ButtonMapping.new()


func bind(orqwa: OrqwaApp) -> void:
	_mapping.bind(orqwa)


## Opens the dialog for the shifter `model` (the core's name) called `device_name`, with the
## assignments as the core has them.
func open(model: String, device_name: String) -> void:
	# A shifter by its own name; the remote is ORQWA's.
	title = (
		tr("Remote: button mapping")
		if model == PHONE_REMOTE
		else tr("%s: button mapping") % device_name
	)
	_mapping.show_shifter(model)
	# As tall as a Click v2's ten rows where the window has room; more scroll, as in a small one.
	UiScale.popup(self, Vector2i(980, 780))


func _init() -> void:
	ok_button_text = tr("Done")
	var scroll: ScrollContainer = UiTheme.scrolling(_mapping)
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	add_child(scroll)


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		ok_button_text = tr("Done")
