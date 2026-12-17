extends SceneTree
## Headless checks of the analysis across rides: the Analysis tab (R61), the power curve and a
## ride's power records on its summary (R62), the power profile (R414), the rides' powers (R415),
## fitness, fatigue and form and the weekly bars (R64), the progress and the FTP the rides show
## (R65), the figures under the curve's marks (R411) and the period's totals and intensity (R412).
## Run: godot --headless --path app -s res://tests/analysis_smoke.gd

const MAIN_SCENE: String = "res://scenes/main.tscn"

var _failed: bool = false


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	_power_curve_chart()
	await _curve_figures()
	_training_overview()
	await _radar_chart()
	_fitness_and_weeks()
	_progress_chart()
	await _analysis_tab()
	if not _failed:
		print("ANALYSIS SMOKE TEST PASSED")
	quit(1 if _failed else 0)


## The power curve (R62): durations named as riders say them, curves scaled to their data.
func _power_curve_chart() -> void:
	var labels: PackedStringArray = PackedStringArray()
	for seconds: float in [5.0, 60.0, 90.0, 1200.0, 3600.0, 5400.0]:
		labels.append(PowerCurveChart.duration_label(seconds))
	_expect(labels, ["5 s", "1 min", "1:30", "20 min", "1 h", "1:30:00"], "durations")
	var chart: PowerCurveChart = PowerCurveChart.new()
	chart.size = Vector2(600, 300)
	root.add_child(chart)
	chart.add_curve(PackedVector2Array(), Color.WHITE)
	var curves: Array = chart.get("_curves")
	_check(curves.is_empty(), "an empty curve is left out")
	chart.add_curve(PackedVector2Array([Vector2(1, 900), Vector2(7200, 210)]), Color.WHITE)
	var longest: float = chart.get("_longest")
	var highest: float = chart.get("_highest")
	_check(longest == 7200.0 and highest == 900.0, "scaled to it")
	var step: float = chart.call("_value_step")
	var top: float = chart.call("_top_value")
	_check(step == 250.0 and top == 1000.0, "round grid lines: %s to %s" % [step, top])
	# Efforts as the core gives them, in W/kg on request.
	chart.clear()
	var efforts: Array = [
		{"duration_s": 5.0, "power": 812.0, "watts_per_kg": 11.6, "start_unix_s": 0},
		{"duration_s": 300.0, "power": 312.4, "watts_per_kg": 4.46, "start_unix_s": 0},
	]
	chart.add_efforts(efforts, Color.WHITE, true)
	var added: Array = chart.get("_curves")
	var first: Dictionary = added[0]
	var points: PackedVector2Array = first["points"]
	_check(points[1] == Vector2(300, 4.46), "per kilogram on the curve: %s" % points)
	chart.free()


## The figures stand centred under their durations on the curve's time axis (R411), wide or
## narrow, in watts or per kilogram, without running into each other: too narrow a column grows.
func _curve_figures() -> void:
	for width: float in [1400.0, 620.0, 450.0]:
		var column: VBoxContainer = VBoxContainer.new()
		column.size = Vector2(width, 500.0)
		root.add_child(column)
		var chart: PowerCurveChart = PowerCurveChart.new()
		chart.custom_minimum_size = Vector2(0.0, 300.0)
		column.add_child(chart)
		chart.add_curve(PackedVector2Array([Vector2(1, 14), Vector2(10800, 3)]), Color.WHITE)
		var figures: CurveFigures = CurveFigures.new(chart)
		column.add_child(figures)
		var shown: Array[Array] = []
		for seconds: int in AnalysisTab.KEY_DURATIONS:
			shown.append([seconds, "12.4 W/kg", "11.8 W/kg"])
		figures.set_figures(shown)
		await process_frame
		await process_frame
		var spans: PackedVector2Array = figures.spans()
		_check(spans.size() == 5, "a figure per duration")
		var end: float = 0.0
		for i: int in range(spans.size()):
			var seconds: int = AnalysisTab.KEY_DURATIONS[i]
			var middle: float = spans[i].x + spans[i].y / 2.0
			var mark: float = chart.axis_x(seconds, chart.size.x)
			_check(absf(middle - mark) < 1.0, "%d s: %.1f under %.1f" % [seconds, middle, mark])
			_check(spans[i].x >= end, "%d s clear of the one before at %d" % [seconds, width])
			end = spans[i].x + spans[i].y
		_check(end <= column.size.x, "the last figure inside the card")
		# The same value is not written twice; without any other there is one line.
		var two_lines: float = figures.get_combined_minimum_size().y
		figures.set_figures([[5, "297 W", "297 W"], [60, "199 W", "199 W"]])
		var written: Array = figures.get("_figures")
		var repeated: String = written[0][2]
		_check(repeated.is_empty(), "a compared value that is the same is left out")
		_check(figures.get_combined_minimum_size().y < two_lines, "and takes no line")
		# A curve that ends at 20 minutes has no mark for the hour.
		chart.clear()
		chart.add_curve(PackedVector2Array([Vector2(1, 9), Vector2(1200, 3)]), Color.WHITE)
		figures.set_figures(shown)
		_check(figures.spans().size() == 4, "no figure without a mark")
		column.free()


## The period's totals against the period before, and how its time splits (R412).
func _training_overview() -> void:
	var tab: AnalysisTab = AnalysisTab.new()
	root.add_child(tab)
	var week: Dictionary = {
		"rides": 3,
		"time_s": 4.5 * 3600.0,
		"distance_m": 120000.0,
		"climbing_m": 900.0,
		"stress": 240.0,
		"work_kj": 2600.0,
	}
	var before: Dictionary = week.duplicate()
	before["time_s"] = 3.0 * 3600.0
	before["stress"] = 300.0
	before["climbing_m"] = 0.0
	tab.call("_fill_totals", week, before)
	var totals: ReflowGrid = tab.get("_totals")
	var written: PackedStringArray = PackedStringArray()
	for cell: Node in totals.get_children():
		written.append(
			"%s %s" % [(cell.get_child(1) as Label).text, (cell.get_child(2) as Label).text]
		)
	_expect(
		written,
		["3 = 0 %", "4:30 h ▲ 50 %", "120 km = 0 %", "900 m ", "240 ▼ 20 %", "2600 kJ = 0 %"],
		"totals and their change"
	)
	tab.call("_fill_totals", week, {})
	var first: Label = totals.get_child(0).get_child(2)
	_check(first.text.is_empty(), "no change without a period before")
	var split: Dictionary = {
		"shares": PackedFloat64Array([0.8, 0.05, 0.15]),
		"pattern": "polarized",
		"power_zones": PackedFloat64Array([3600.0, 7200.0, 0.0, 0.0, 600.0, 0.0, 0.0]),
	}
	tab.call("_fill_intensity", split)
	var card: Control = tab.get("_intensity_card")
	var pattern: Label = tab.get("_pattern")
	_check(card.visible and pattern.text == "Polarized", "the split is named: " + pattern.text)
	tab.call("_fill_intensity", {})
	_check(not card.visible, "no split without power")
	tab.free()


## The power profile (R414): a spoke per duration against a typical rider, what it says, and a
## rim that moves out for riders beyond that one.
func _radar_chart() -> void:
	var tab: AnalysisTab = AnalysisTab.new()
	root.add_child(tab)
	var axes: Array = [
		{"duration_s": 5.0, "power": 800.0, "share": 0.5, "best_share": 0.6, "typical": 12.0},
		{"duration_s": 60.0, "power": null, "share": null, "best_share": null, "typical": 6.0},
		{"duration_s": 1200.0, "power": 250.0, "share": 0.8, "best_share": 0.8, "typical": 3.8},
	]
	var about: Label = tab.get("_profile_about")
	var legend: Container = tab.get("_profile_legend")
	tab.call("_fill_profile", {"axes": axes}, "Last 6 weeks", false)
	var radar: RadarChart = tab.get("_radar")
	var spokes: Array = radar.get("_spokes")
	var shares: Array = spokes.map(func(spoke: Dictionary) -> float: return spoke["share"])
	_check(shares == [0.5, -1.0, 0.8], "a spoke without a ride of the period: %s" % [shares])
	var values: Array = spokes.map(func(spoke: Dictionary) -> String: return spoke["value"])
	_check(values == ["800 W", "--", "250 W"], "the period's values: %s" % [values])
	_check(about.text.contains("20 minutes"), "an incomplete profile says so: " + about.text)
	_check(legend.get_child_count() == 3, "the rider's older best named beside the period")
	_check(radar.rim() == 1.0, "the typical rider at the rim")
	axes[0]["share"] = 1.3
	axes[0]["best_share"] = 1.3
	axes[1]["share"] = 0.9
	axes[1]["best_share"] = 0.9
	var profile: Dictionary = {"axes": axes, "strongest_s": 5.0, "weakest_s": 1200.0}
	tab.call("_fill_profile", profile, "All time", true)
	_check(radar.rim() == 1.5, "room for a rider beyond the typical one: %s" % radar.rim())
	_check(
		about.text.begins_with("Strongest over 5 s, weakest over 20 min."),
		"strengths in words: " + about.text
	)
	_check(legend.get_child_count() == 2, "no older best where the period holds them all")
	_ride_powers(tab)
	tab.free()
	_aerobic_card()
	_sensors_card()
	_ride_effort()
	await _tapped_charts()


## The rides' powers (R415): the latest ride's figures, then those of the one pointed at.
func _ride_powers(tab: AnalysisTab) -> void:
	var card: Control = tab.get("_rides_card")
	tab.call("_fill_rides", [], false)
	_check(not card.visible, "no card without rides")
	var surgy: Dictionary = {
		"start_unix_s": _local_day(20738),
		"name": "Surgy",
		"elapsed_s": 3682.0,
		"average": 122.0,
		"normalized": 145.0,
		"variability": 1.19,
		"ftp": 232.0,
		"intensity": 0.62,
		"stress": 40.0,
		"heart_rate": 128.0,
		"cadence": 71.6,
		"drift": null,
	}
	var steady: Dictionary = surgy.duplicate()
	steady["name"] = "Steady"
	steady["ftp"] = null
	steady["intensity"] = null
	steady["variability"] = null
	steady["drift"] = -0.012
	tab.call("_fill_rides", [surgy, steady], false)
	var title: Label = tab.get("_ride_title")
	_check(card.visible and title.text.ends_with("Steady"), "the latest ride first: " + title.text)
	var bars: RideBars = tab.get("_rides")
	bars.size = Vector2(800.0, 220.0)
	var motion: InputEventMouseMotion = InputEventMouseMotion.new()
	motion.position = Vector2(100.0, 100.0)
	bars.call("_gui_input", motion)
	_check(title.text.ends_with("Surgy"), "then the one pointed at: " + title.text)
	var figures: Container = tab.get("_ride_figures")
	var written: PackedStringArray = PackedStringArray()
	for cell: Node in figures.get_children():
		written.append((cell.get_child(1) as Label).text)
	_expect(
		written, ["122 W", "145 W", "1.19", "62 %", "40", "128 bpm", "72 rpm"], "a ride's figures"
	)
	var tap: InputEventMouseButton = InputEventMouseButton.new()
	tap.button_index = MOUSE_BUTTON_LEFT
	tap.pressed = true
	tap.position = Vector2(700.0, 100.0)
	bars.call("_gui_input", tap)
	_check(title.text.ends_with("Steady"), "or tapped: " + title.text)


## Efficiency with the drift under it (R416), which may be negative and may be unknown.
func _aerobic_card() -> void:
	var card: AerobicCard = AerobicCard.new()
	root.add_child(card)
	var rows: Control = card.get("_drift_rows")
	var starts: PackedInt64Array = PackedInt64Array([0, 604800])
	var progress: Dictionary = {
		"monthly": false,
		"start_unix_s": starts,
		"efficiency": PackedFloat64Array([-1.0, 1.1]),
		"drift": PackedFloat64Array([NAN, NAN]),
	}
	card.show_progress(progress)
	_check(card.visible and not rows.visible, "no drift without long rides")
	var trend: TrendChart = card.get("_efficiency")
	var efficiency: String = trend.call("_format", 1.234, true)
	_check(efficiency == "1.23 W/bpm", "efficiency: " + efficiency)
	progress["drift"] = PackedFloat64Array([-1.5, NAN])
	card.show_progress(progress)
	var chart: TrendChart = card.get("_drift")
	var span: Vector2 = chart.call("_value_range")
	_check(rows.visible and span.x < -1.5 and span.y > 0.0, "a negative drift: %s" % span)
	progress["efficiency"] = PackedFloat64Array([-1.0, -1.0])
	card.show_progress(progress)
	_check(not card.visible, "no card without endurance rides")
	card.free()


## The highest heart rates and the cadence at each power (R418), each only with its sensor.
func _sensors_card() -> void:
	var card: SensorsCard = SensorsCard.new()
	root.add_child(card)
	var highest: Dictionary = {
		"period":
		[
			{"duration_s": 5.0, "heart_rate": 171.0, "start_unix_s": 0},
			{"duration_s": 3600.0, "heart_rate": 148.4, "start_unix_s": 0},
		],
		"compare": [],
	}
	var use: Dictionary = {
		"cadence": PackedInt64Array([70, 85]),
		"power": PackedInt64Array([180, 240]),
		"seconds": PackedFloat64Array([600.0, 60.0]),
		"cadence_step": 5,
		"power_step": 20,
		"easy": null,
		"moderate": 71.8,
		"hard": 87.0,
		"ftp": 232.0,
	}
	card.show_period(highest, use, "Last 6 weeks", "All time")
	_check(card.visible, "both shown")
	var chart: PowerCurveChart = card.get("_heart_rate")
	_check(chart.base > 0.0 and chart.base < 148.0, "from near the lowest: %s" % chart.base)
	var cadence: CadenceChart = card.get("_cadence")
	# Twelve columns of 50 from 50 rpm and thirteen rows of 20.
	cadence.size = Vector2(650.0, 302.0)
	cadence.call("_gui_input", _tap(Vector2(40.0 + 4.5 * 50.0, 282.0 - 9.5 * 20.0)))
	var cell_tapped: Vector2i = cadence.get("_hover")
	_check(cell_tapped == Vector2i(4, 9), "the cell tapped: %s" % cell_tapped)
	var written: PackedStringArray = PackedStringArray()
	var figures: Control = card.get("_cadence_figures")
	for cell: Node in figures.get_children():
		written.append((cell.get_child(1) as Label).text)
	_expect(written, ["--", "72 rpm", "87 rpm"], "cadence by intensity")
	highest["period"] = []
	use["seconds"] = PackedFloat64Array()
	card.show_period(highest, use, "Last 6 weeks", "All time")
	_check(not card.visible, "neither without sensors")
	card.free()


## A ride's reserve and hard efforts (R417).
func _ride_effort() -> void:
	var effort: RideEffort = RideEffort.new()
	root.add_child(effort)
	var interval: Dictionary = {
		"start_s": 600.0,
		"duration_s": 300.0,
		"power": 262.0,
		"share": 1.13,
		"heart_rate": null,
		"max_heart_rate": null,
		"cadence": 88.0,
	}
	var ride: Dictionary = {
		"critical_power": 232.0,
		"w_prime_kj": 20.0,
		"assumed": true,
		"lowest_kj": 11.0,
		"balance_kj": PackedVector2Array([Vector2(0, 20), Vector2(900, 11), Vector2(1800, 19)]),
		"intervals": [interval],
	}
	effort.show_effort(ride)
	var about: Label = effort.get("_about")
	_check(about.text.contains("232 W") and about.text.contains("55 %"), about.text)
	var table: GridContainer = effort.get("_table")
	_check(table.columns == 5, "no heart-rate columns without a strap")
	_check((table.get_child(6) as Label).text == "5 min", "the effort's length")
	ride["lowest_kj"] = -0.5
	effort.show_effort(ride)
	_check(about.text.contains(" 0 %"), "about empty is empty: " + about.text)
	ride["lowest_kj"] = -2.0
	ride["intervals"] = []
	effort.show_effort(ride)
	_check(not about.text.contains("-"), "never below empty: " + about.text)
	_check(not table.visible, "no table without efforts")
	effort.show_effort({})
	_check(not effort.visible, "nothing without power")
	effort.free()


## A tap reads a chart off, and it stays read once the finger lifts (R419).
func _tapped_charts() -> void:
	var chart: PowerCurveChart = PowerCurveChart.new()
	chart.size = Vector2(600.0, 300.0)
	root.add_child(chart)
	chart.add_curve(PackedVector2Array([Vector2(1, 900), Vector2(3600, 200)]), Color.BLUE)
	await process_frame
	for pressed: bool in [true, false]:
		var touch: InputEventScreenTouch = InputEventScreenTouch.new()
		touch.pressed = pressed
		touch.position = Vector2(300.0, 150.0)
		Input.parse_input_event(touch)
		await process_frame
		await process_frame
	var hover_s: float = chart.get("_hover_s")
	_check(hover_s > 1.0, "a tap reads the curve: %s" % hover_s)
	chart.notification(Control.NOTIFICATION_MOUSE_EXIT)
	hover_s = chart.get("_hover_s")
	_check(hover_s > 1.0, "still read after the finger lifts")
	var motion: InputEventMouseMotion = InputEventMouseMotion.new()
	motion.position = Vector2(300.0, 150.0)
	chart.call("_gui_input", motion)
	chart.notification(Control.NOTIFICATION_MOUSE_EXIT)
	hover_s = chart.get("_hover_s")
	_check(hover_s < 0.0, "a mouse that leaves ends it")
	chart.free()


static func _tap(at: Vector2) -> InputEventMouseButton:
	var tap: InputEventMouseButton = InputEventMouseButton.new()
	tap.button_index = MOUSE_BUTTON_LEFT
	tap.pressed = true
	tap.position = at
	return tap


## Form's bands as intervals.icu names them, and the weeks' bars for each metric (R64).
func _fitness_and_weeks() -> void:
	var bands: PackedStringArray = PackedStringArray()
	for form: float in [30.0, 10.0, 0.0, -20.0, -40.0]:
		bands.append(FitnessChart.band(form))
	_expect(bands, ["Transition", "Fresh", "Grey zone", "Optimal", "High risk"], "form bands")
	_check(FitnessChart.short_date(_local_day(20738)) == "12 Oct", "a short date")
	var weeks: PackedStringArray = PackedStringArray()
	for monday: int in [20738, 20724]:
		weeks.append(FitnessChart.week_dates(_local_day(monday)))
	_expect(weeks, ["12–18 Oct", "28 Sep – 4 Oct"], "a week's days, Monday to Sunday (R140)")
	_check(ChartKit.label_indices(4, 900.0, 60.0) == [0, 1, 2, 3], "every week named if it fits")
	_check(
		ChartKit.label_indices(14, 900.0, 78.0) == [1, 3, 5, 7, 9, 11, 13],
		"else evenly spread up to the latest"
	)
	var tab: AnalysisTab = AnalysisTab.new()
	root.add_child(tab)
	var week: Dictionary = {
		"start_unix_s": 86400 * 20738,
		"rides": 3,
		"time_s": 4.5 * 3600.0,
		"distance_m": 120000.0,
		"climbing_m": 900.0,
		"stress": 240.0,
		"power_zones": PackedFloat64Array([0.0, 7200.0, 3600.0, 0.0, 1800.0, 0.0, 0.0]),
		"heart_rate_zones": PackedFloat64Array([0.0, 9000.0, 7200.0, 0.0, 0.0]),
	}
	var time: PackedFloat64Array = tab.call("_week_values", week, 0)
	var zones: PackedFloat64Array = tab.call("_week_values", week, 5)
	_check(time == PackedFloat64Array([4.5]), "hours a week: %s" % time)
	_check(zones.size() == 7 and zones[1] == 2.0, "hours in each power zone: %s" % zones)
	tab.set("_imperial", true)
	var miles: PackedFloat64Array = tab.call("_week_values", week, 1)
	_check(absf(miles[0] - 74.56) < 0.01, "miles in imperial units: %s" % miles)
	var hours: Callable = tab.call("_week_format", 0)
	var written: String = hours.call(4.5)
	_check(written == "4:30 h", "hours written as h:mm: %s" % written)
	tab.set("_weeks", [week])
	var metric: OptionButton = tab.get("_weekly_metric")
	metric.select(5)
	tab.call("_fill_weekly")
	var legend: HFlowContainer = tab.get("_zone_legend")
	_check(legend.get_child_count() == 7, "the power zones named under stacked bars")
	tab.free()


## Progress (R65): weeks named by their days (R140), months by name, gaps where nothing was
## ridden.
func _progress_chart() -> void:
	var chart: TrendChart = TrendChart.new()
	root.add_child(chart)
	var october: int = _local_day(20727)
	chart.set_periods(PackedInt64Array([october - 86400 * 30, october]), true)
	var month: String = chart.call("_period_name", 1, true)
	_check(month == "Oct 2026", "a month in full: %s" % month)
	chart.set_periods(PackedInt64Array([_local_day(20738)]), false)
	var week: String = chart.call("_period_name", 0, true)
	_check(week == "12–18 Oct", "a week Monday to Sunday: %s" % week)
	chart.add_series(PackedFloat64Array([250.0, -1.0]), Color.WHITE, "20 min", false, false)
	var span: Vector2 = chart.call("_value_range")
	_check(span.x < 250.0 and span.y > 250.0, "room around the values: %s" % span)
	chart.free()


## The Analysis tab (R61) after History, its figures from the efforts the core gives (R62),
## and a ride's power records on its summary.
func _analysis_tab() -> void:
	var main: Control = (load(MAIN_SCENE) as PackedScene).instantiate()
	root.add_child(main)
	await process_frame
	var start: StartPage = main.get_node("StartPage")
	var tab_bar: TabBar = start.get("_tab_bar")
	_check(tab_bar.get_tab_title(StartPage.Tab.ANALYSIS) == "Analysis", "an Analysis tab")
	var tabs: TabContainer = start.get("_tabs")
	tabs.current_tab = StartPage.Tab.ANALYSIS
	var analysis: AnalysisTab = start.get("_analysis")
	var empty: Label = analysis.get("_empty")
	var content: Control = analysis.get("_content")
	var scroll: ScrollContainer = analysis.get("_scroll")
	var period: Control = analysis.get("_period")
	_check(scroll.is_ancestor_of(period), "the period scrolls with the sections")
	var radar: Control = analysis.get("_radar")
	var curve: Control = analysis.get("_chart")
	var per_kg: Control = analysis.get("_per_kg")
	var compare: Control = analysis.get("_compare")
	var settings: Node = per_kg.get_parent()
	var card: Node = settings.get_parent()
	_check(
		(
			compare.get_parent() == settings
			and card.is_ancestor_of(radar)
			and card.is_ancestor_of(curve)
		),
		"one power card: its two settings in a row over the curve and the profile"
	)
	_check(per_kg.get_index() < compare.get_index(), "per kilogram first, then the comparison")
	# A ticked box under the pointer keeps its place and its text: no state adds margins.
	var theme: Theme = UiTheme.build()
	for state: String in ["normal", "hover", "pressed", "hover_pressed", "disabled"]:
		var box: StyleBox = theme.get_stylebox(state, "CheckBox")
		_check(box.get_minimum_size() == Vector2.ZERO, "no margins on a %s check box" % state)
	for state: String in ["font_pressed_color", "font_hover_pressed_color"]:
		var ink: Color = theme.get_color(state, "CheckBox")
		_check(ink == UiTheme.TEXT, "a ticked box's text reads on light and dark: %s" % state)
	_check(empty.visible != content.visible, "the curve or why there is none")
	var efforts: Array = [
		{"duration_s": 5.0, "power": 812.0, "watts_per_kg": 11.6, "start_unix_s": 0},
		{"duration_s": 300.0, "power": 312.4, "watts_per_kg": 4.46, "start_unix_s": 0},
	]
	var five_minutes: Dictionary = AnalysisTab._effort(efforts, 300)
	_check(AnalysisTab._value_text(five_minutes, false) == "312 W", "watts")
	_check(AnalysisTab._value_text(five_minutes, true) == "4.5 W/kg", "per kilogram")
	_check(AnalysisTab._value_text(AnalysisTab._effort(efforts, 60), false) == "--", "no effort")
	# The FTP the rides show (R65): with the model, or from the best 20 minutes.
	analysis.call(
		"_show_estimate",
		{"ftp_w": 262.0, "method": "critical_power", "w_prime_kj": 18.4, "max_power_w": 900.0}
	)
	var estimate: Label = analysis.get("_estimate_text")
	var use: Button = analysis.get("_estimate_button")
	_check(estimate.text.contains("262 W") and estimate.text.contains("18.4 kJ"), estimate.text)
	_check(use.text == "Use 262 W", "a button to take it: %s" % use.text)
	analysis.call("_show_estimate", {"ftp_w": 240.0, "method": "twenty_minutes"})
	_check(estimate.text.contains("20 minutes"), estimate.text)
	analysis.call("_show_estimate", {})
	var row: Control = analysis.get("_estimate_row")
	_check(not row.visible, "nothing to offer without 20 minutes")
	var history: HistoryScreen = main.get_node("HistoryScreen")
	var ride: Dictionary = {
		"power_records": PackedFloat64Array([300.0]),
		"power_curve": PackedVector2Array([Vector2(5, 700), Vector2(300, 312.4)]),
	}
	var records: PowerRecordBadges = history.get("_power_records")
	records.show_ride(ride)
	var badges: Array[Node] = records.get_children()
	_check(
		badges.size() == 1 and (badges[0] as Label).text == "★ Best 5 min: 312 W",
		"a ★ per power record"
	)
	main.free()


func _expect(actual: PackedStringArray, expected: Array, what: String) -> void:
	_check(actual == PackedStringArray(expected), "%s: %s" % [what, actual])


func _check(condition: bool, what: String) -> void:
	if not condition:
		push_error("ANALYSIS SMOKE TEST FAILED: " + what)
		_failed = true


## The start of day `day` (days since 1970) in local time, as the core sends periods
## (`fitness::day_start`): the charts name them in local time, so a test west of UTC gets the
## same dates.
static func _local_day(day: int) -> int:
	var bias_minutes: int = Time.get_time_zone_from_system().get("bias", 0)
	return 86400 * day - bias_minutes * 60
