class_name RideChartPanel
extends PanelContainer
## The ride so far over time (R56, R73): power, heart rate and cadence, each hidden and shown by
## its key. The middle of the screen in a workout on its own, and under the map in a ride without
## the 3D world (R426). A structured workout's steps lie behind the lines.

## The live chart follows the ride at this pace.
const EVERY_S: float = 1.0
## Its time axis starts this long, so the first minutes do not stretch.
const MIN_S: float = 600.0

var chart: RideChart = RideChart.new()
var _plan: WorkoutChart = WorkoutChart.new()
## Each series' key, by name.
var _legend: Dictionary[String, Button] = {}
var _left: float = 0.0


func _init() -> void:
	chart.min_duration = MIN_S
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	var rows: VBoxContainer = VBoxContainer.new()
	var legend: HBoxContainer = HBoxContainer.new()
	legend.add_theme_constant_override("separation", 16)
	# i18n-begin
	for entry: Array in [
		["power", "Power", UiTheme.POWER_COLOR],
		["heart_rate", "Heart rate", UiTheme.HEART_RATE_COLOR],
		["cadence", "Cadence", UiTheme.CADENCE_COLOR],
	]:
		# i18n-end
		var series: String = entry[0]
		var key_name: String = entry[1]
		var key_color: Color = entry[2]
		# The choice holds for later rides until ORQWA closes.
		var key: Button = chart.legend_key(series, key_name, key_color)
		_legend[series] = key
		legend.add_child(key)
	rows.add_child(legend)
	# A structured workout's steps lie behind the power and heart rate, on the same scales.
	var area: Control = Control.new()
	area.size_flags_vertical = Control.SIZE_EXPAND_FILL
	for drawn: Control in [_plan, chart]:
		drawn.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
		area.add_child(drawn)
	_plan.modulate = Color(1, 1, 1, 0.4)
	_plan.hide()
	rows.add_child(area)
	add_child(rows)


## Empties the chart for a new ride.
func begin(max_heart_rate: float) -> void:
	chart.set_series(PackedVector2Array(), PackedVector2Array(), PackedVector2Array())
	show_legend(PackedVector2Array(), PackedVector2Array())
	_left = 0.0
	scale_heart_rate(max_heart_rate)


## Heart-rate zones span half the maximum to the maximum: the chart shows all of them.
func scale_heart_rate(max_heart_rate: float) -> void:
	chart.heart_rate_range = Vector2(max_heart_rate * 0.5, max_heart_rate)


## A structured workout's steps over the chart, its time axis as long as the workout.
func show_plan(workout: Dictionary, ftp: float) -> void:
	var plan: Dictionary = workout.get("plan", {})
	_plan.visible = not plan.is_empty()
	chart.min_duration = MIN_S
	chart.power_range = Vector2.ZERO
	if plan.is_empty():
		return
	var steps: Array = plan["steps"]
	_plan.set_steps(steps, ftp)
	var duration: float = plan["duration_s"]
	chart.min_duration = duration
	chart.power_range = Vector2(0.0, _plan.top_w())


## Follows the ride in `state` (`OrqwaApp.ride_state()`) while the panel shows.
func update(delta: float, orqwa: OrqwaApp, state: Dictionary) -> void:
	if not visible:
		return
	_left -= delta
	if _left > 0.0:
		return
	_left = EVERY_S
	_plan.progress_s = _workout_elapsed(state)
	var series: Dictionary = orqwa.ride_chart(600)
	var power: PackedVector2Array = series["power"]
	var heart_rate: PackedVector2Array = series["heart_rate"]
	var cadence: PackedVector2Array = series["cadence"]
	chart.set_series(PackedVector2Array(), power, heart_rate, cadence)
	show_legend(heart_rate, cadence)


## Keys only for what a sensor measures so far; power always comes from the trainer.
func show_legend(heart_rate: PackedVector2Array, cadence: PackedVector2Array) -> void:
	_legend["heart_rate"].visible = not heart_rate.is_empty()
	_legend["cadence"].visible = not cadence.is_empty()


## Time into a structured workout: ahead of the ride's once steps were skipped (#139).
static func _workout_elapsed(state: Dictionary) -> float:
	var workout: Variant = state["workout"]
	if workout is Dictionary:
		var progress: Variant = workout["progress"]
		if progress is Dictionary:
			return progress["elapsed_s"]
	return state["elapsed_s"]
