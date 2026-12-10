class_name ImportProgress
extends HBoxContainer
## How far a course being added has come (R85): a pedalling logo, a bar weighted by how long
## each step of preparing a route takes, what is being done, and a way to stop.

## The rider pressed Cancel.
signal canceled

## Each step of preparing a route by the share of the bar it fills, as the core names it.
const STEP_WEIGHTS: Dictionary[String, Vector2] = {
	"Reading route": Vector2(0.0, 0.02),
	"Downloading map data": Vector2(0.02, 0.6),
	"Correcting elevations": Vector2(0.6, 0.75),
	"Downloading the course map": Vector2(0.75, 0.78),
	"Finding the countries": Vector2(0.78, 0.8),
	# One or the other: the world is built here only while courses are kept ready to ride.
	"Downloading the terrain": Vector2(0.8, 1.0),
	"Building 3D world": Vector2(0.8, 1.0),
}

var _bar: ProgressBar = ProgressBar.new()
var _label: Label = Label.new()
## Pedals through the import, also where its count stands still (the route fitted to the map
## after its elevations, say).
var _logo: LogoSpinner = LogoSpinner.new(36.0)
## Gives up on an import that takes too long or hangs (#219); what was downloaded is kept.
var _cancel: Button = Button.new()


func _init() -> void:
	add_theme_constant_override("separation", 16)
	_logo.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	add_child(_logo)
	_bar.custom_minimum_size = Vector2(360, 20)
	_bar.max_value = 1.0
	_bar.show_percentage = false
	_bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	add_child(_bar)
	_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_child(_label)
	_cancel.text = tr("Cancel")
	_cancel.pressed.connect(canceled.emit)
	add_child(_cancel)
	hide()


## Shows `text` over an empty bar; `cancelable` offers Cancel, else the work cannot be stopped
## and the bar only moves (`steady` false) or fills as told.
func start(text: String, cancelable: bool = true, steady: bool = true) -> void:
	_bar.indeterminate = not steady
	_bar.value = 0.0
	_cancel.visible = cancelable
	_label.text = text
	show()


## Fills the bar to `share` of the whole.
func set_share(share: float) -> void:
	_bar.value = share


## The core is at `done` of `total` `unit`s of `step`, in its words.
func step(step_name: String, unit: String, done: int, total: int) -> void:
	var share: Vector2 = STEP_WEIGHTS.get(step_name, Vector2(0.0, 1.0))
	_bar.value = lerpf(share.x, share.y, float(done) / float(maxi(total, 1)))
	_label.text = "%s… %d / %d %s" % [tr(step_name), done, total, tr(unit)]
