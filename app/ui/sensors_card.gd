class_name SensorsCard
extends PanelContainer
## The highest heart rates beside the cadence at each power (R418) on the Analysis tab, under
## each other in a small window (R94). Each hides without its sensor, and the card without both.

var _heart_rate_rows: VBoxContainer = VBoxContainer.new()
var _heart_rate_legend: HBoxContainer = HBoxContainer.new()
var _heart_rate: PowerCurveChart = PowerCurveChart.new()
var _heart_rate_figures: CurveFigures = CurveFigures.new(_heart_rate)
var _cadence_rows: VBoxContainer = VBoxContainer.new()
var _cadence: CadenceChart = CadenceChart.new()
var _cadence_figures: HFlowContainer = HFlowContainer.new()


func _init() -> void:
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var grid: ReflowGrid = ReflowGrid.new()
	grid.add_theme_constant_override("h_separation", 32)
	grid.add_theme_constant_override("v_separation", 24)
	_column(
		_heart_rate_rows,
		tr("Highest heart rate"),
		tr("The highest heart rate you held for each length of time.")
	)
	_heart_rate_legend.add_theme_constant_override("separation", 18)
	_heart_rate_rows.add_child(_heart_rate_legend)
	_heart_rate.unit = "bpm"
	_heart_rate.marked = AnalysisTab.KEY_DURATIONS
	_heart_rate.custom_minimum_size = Vector2(380, 280)
	_heart_rate_rows.add_child(_heart_rate)
	_heart_rate_rows.add_child(_heart_rate_figures)
	grid.add_child(_heart_rate_rows)
	_column(
		_cadence_rows,
		tr("Cadence and power"),
		tr("Where you pedal: rpm along, watts up. The stronger the color, the longer.")
	)
	var legend: HBoxContainer = HBoxContainer.new()
	legend.add_child(ChartKit.legend_key(tr("FTP"), UiTheme.TEXT, true))
	_cadence_rows.add_child(legend)
	_cadence.custom_minimum_size = Vector2(380, 280)
	_cadence_rows.add_child(_cadence)
	_cadence_figures.add_theme_constant_override("h_separation", 40)
	_cadence_rows.add_child(_cadence_figures)
	grid.add_child(_cadence_rows)
	add_child(grid)


## Shows `OrqwaApp.heart_rate_curves()` and `OrqwaApp.cadence_use()` of a period, the period and
## what it is compared with named in the legend.
func show_period(
	highest: Dictionary, use: Dictionary, period_name: String, compare_name: String
) -> void:
	_fill_heart_rate(highest, period_name, compare_name)
	_fill_cadence(use)
	visible = _heart_rate_rows.visible or _cadence_rows.visible


## Starts a column of a card in `rows` with its title and what it shows.
static func _column(rows: VBoxContainer, title: String, meaning: String) -> void:
	rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	rows.add_theme_constant_override("separation", 12)
	rows.add_child(UiTheme.caption(title))
	var about: Label = Label.new()
	about.text = meaning
	about.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	about.add_theme_color_override("font_color", UiTheme.MUTED)
	rows.add_child(about)


## The highest heart rates of the period over those compared with, as
## `OrqwaApp.heart_rate_curves()` gives them.
func _fill_heart_rate(highest: Dictionary, period_name: String, compare_name: String) -> void:
	var current: Array = highest["period"]
	var compared: Array = highest["compare"]
	# Where the period holds every highest, the two curves are one.
	if compared == current:
		compared = []
	_heart_rate_rows.visible = not current.is_empty()
	_heart_rate.clear()
	var lowest: float = INF
	for curve: Array in [current, compared]:
		var points: PackedVector2Array = PackedVector2Array()
		var dates: PackedStringArray = PackedStringArray()
		for held: Dictionary in curve:
			var duration_s: float = held["duration_s"]
			var heart_rate: float = held["heart_rate"]
			var start: int = held["start_unix_s"]
			lowest = minf(lowest, heart_rate)
			points.append(Vector2(duration_s, heart_rate))
			dates.append(UiTheme.date(start).get_slice(",", 0))
		var color: Color = ChartKit.crimson() if curve == current else UiTheme.MUTED
		_heart_rate.add_curve(points, color, dates)
	if current.is_empty():
		return
	_heart_rate.base = maxf(floorf((lowest - 5.0) / 20.0) * 20.0, 0.0)
	ChartKit.clear(_heart_rate_legend)
	_heart_rate_legend.add_child(ChartKit.legend_key(period_name, ChartKit.crimson()))
	if not compared.is_empty():
		_heart_rate_legend.add_child(ChartKit.legend_key(compare_name, UiTheme.MUTED))
	var figures: Array[Array] = []
	for seconds: int in AnalysisTab.KEY_DURATIONS:
		var held: Dictionary = _held(current, seconds)
		var other: Dictionary = _held(compared, seconds)
		(
			figures
			. append(
				[
					seconds,
					_beats_text(held),
					"" if other.is_empty() else _beats_text(other),
				]
			)
		)
	_heart_rate_figures.set_figures(figures)


static func _beats_text(held: Dictionary) -> String:
	if held.is_empty():
		return "--"
	var heart_rate: float = held["heart_rate"]
	return "%d bpm" % roundi(heart_rate)


## The cadence at each power, as `OrqwaApp.cadence_use()` gives it, and its average by
## intensity.
func _fill_cadence(use: Dictionary) -> void:
	var seconds: PackedFloat64Array = use["seconds"]
	_cadence_rows.visible = not seconds.is_empty()
	if seconds.is_empty():
		return
	_cadence.set_use(use)
	ChartKit.clear(_cadence_figures)
	# The names of the training intensity's legend.
	for entry: Array in [
		["Easy (Z1–2)", use["easy"]],
		["Moderate (Z3–4)", use["moderate"]],
		["Hard (Z5–7)", use["hard"]],
	]:
		var caption: String = entry[0]
		var text: String = "--"
		if entry[1] != null:
			var cadence: float = entry[1]
			text = "%d rpm" % roundi(cadence)
		_cadence_figures.add_child(ChartKit.figure(caption, text, ""))


static func _held(curve: Array, seconds: int) -> Dictionary:
	for held: Dictionary in curve:
		var duration_s: float = held["duration_s"]
		if roundi(duration_s) == seconds:
			return held
	return {}
