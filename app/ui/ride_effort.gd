class_name RideEffort
extends VBoxContainer
## What a ride asked of the rider (R417), on its page: the anaerobic reserve left along it and
## its hard efforts in a table. Hidden for rides without power or FTP.

const CELL: int = 14
## How far below empty, as a share of the full reserve, still passes for empty: no model is closer.
const ABOUT_EMPTY: float = 0.05

var _about: Label = Label.new()
var _chart: ReserveChart = ReserveChart.new()
var _legend: HFlowContainer = HFlowContainer.new()
var _table: GridContainer = GridContainer.new()
var _area: ScrollContainer = ScrollContainer.new()
var _none: Label = Label.new()


func _init() -> void:
	add_theme_constant_override("separation", 8)
	add_child(UiTheme.caption(tr("Anaerobic reserve and hard efforts")))
	_about.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	_about.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_about.add_theme_color_override("font_color", UiTheme.MUTED)
	add_child(_about)
	_legend.add_theme_constant_override("h_separation", 18)
	_legend.add_child(ChartKit.legend_key(tr("Reserve left (W′)"), ChartKit.blue()))
	_legend.add_child(ChartKit.legend_key(tr("Hard effort"), ChartKit.amber()))
	add_child(_legend)
	_chart.custom_minimum_size = Vector2(0, 200)
	add_child(_chart)
	_table.add_theme_constant_override("v_separation", 4)
	# Seven columns are wider than a small window's page: closer together there, and scrolled
	# sideways if that is not enough, rather than pushing the page off the window.
	_area.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_area.add_child(_table)
	_area.resized.connect(_space_columns)
	add_child(_area)
	_none.text = tr("No hard efforts: none of 30 s near your FTP, nor a sprint of 10 s.")
	_none.add_theme_color_override("font_color", UiTheme.MUTED)
	add_child(_none)


## Shows `effort` as `OrqwaApp.ride_detail()` gives it.
func show_effort(effort: Dictionary) -> void:
	visible = not effort.is_empty()
	if effort.is_empty():
		return
	_chart.set_effort(effort)
	var critical_power: float = effort["critical_power"]
	var w_prime_kj: float = effort["w_prime_kj"]
	var lowest_kj: float = effort["lowest_kj"]
	var assumed: bool = effort["assumed"]
	var shown: String = (
		tr("Assumes %.0f kJ above your FTP of %d W: hard efforts of 2 to 20 minutes show yours.")
		if assumed
		else tr("From your best efforts: %.1f kJ above a critical power of %d W.")
	)
	_about.text = shown % [w_prime_kj, roundi(critical_power)]
	_about.text += " "
	if lowest_kj < -ABOUT_EMPTY * w_prime_kj:
		_about.text += tr("You did more than that allows, so you are stronger than it assumes.")
	else:
		_about.text += tr("Lowest: %d %%.") % roundi(maxf(lowest_kj, 0.0) / w_prime_kj * 100.0)
	var intervals: Array = effort["intervals"]
	_fill_table(intervals)


func _fill_table(intervals: Array) -> void:
	ChartKit.clear(_table)
	_none.visible = intervals.is_empty()
	_table.visible = not intervals.is_empty()
	_area.visible = _table.visible
	var with_heart_rate: bool = false
	var with_cadence: bool = false
	for interval: Dictionary in intervals:
		with_heart_rate = with_heart_rate or interval["heart_rate"] != null
		with_cadence = with_cadence or interval["cadence"] != null
	# i18n-begin
	var heads: Array[String] = ["Start", "Time", "Power", "Of FTP"]
	if with_heart_rate:
		heads.append_array(["Heart rate", "Max heart rate"])
	if with_cadence:
		heads.append("Cadence")
	# i18n-end
	_table.columns = heads.size()
	for head: String in heads:
		_table.add_child(UiTheme.caption(head))
	for interval: Dictionary in intervals:
		var start: float = interval["start_s"]
		var duration: float = interval["duration_s"]
		var share: float = interval["share"]
		_cell(UiTheme.duration(start), UiTheme.MUTED)
		_cell(PowerCurveChart.duration_label(duration), UiTheme.TEXT)
		_cell(_number(interval["power"], "W"), UiTheme.TEXT)
		_cell("%d %%" % roundi(share * 100.0), UiTheme.TEXT)
		if with_heart_rate:
			_cell(_number(interval["heart_rate"], "bpm"), UiTheme.TEXT)
			_cell(_number(interval["max_heart_rate"], "bpm"), UiTheme.TEXT)
		if with_cadence:
			_cell(_number(interval["cadence"], "rpm"), UiTheme.TEXT)


func _space_columns() -> void:
	_table.add_theme_constant_override("h_separation", 28 if _area.size.x >= 640.0 else 12)


func _cell(text: String, color: Color) -> void:
	var label: Label = Label.new()
	label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	label.text = text
	label.add_theme_font_size_override("font_size", CELL)
	label.add_theme_color_override("font_color", color)
	_table.add_child(label)


static func _number(value: Variant, unit: String) -> String:
	if value == null:
		return "--"
	var number: float = value
	return "%d %s" % [roundi(number), unit]
