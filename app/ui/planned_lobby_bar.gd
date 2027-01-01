class_name PlannedLobbyBar
extends PanelContainer
# gdlint: disable=max-line-length
## Above the lobby of a planned group ride (R425): what is ridden, when it starts, and for the
## organizer more time or calling it off. Start now is the group's own main button.

var _orqwa: OrqwaApp
var _title: Label = Label.new()
var _line: Label = Label.new()
var _delay: Button = Button.new()
var _cancel: Button = Button.new()
var _confirm: ConfirmationDialog = ConfirmationDialog.new()
## The planned ride shown, by its id.
var _id: String = ""


func bind(orqwa: OrqwaApp) -> void:
	_orqwa = orqwa


func _ready() -> void:
	var row: HFlowContainer = HFlowContainer.new()
	row.add_theme_constant_override("h_separation", 12)
	row.add_theme_constant_override("v_separation", 10)
	add_child(row)
	var text: VBoxContainer = VBoxContainer.new()
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	text.custom_minimum_size.x = 300
	_title.add_theme_font_size_override("font_size", 19)
	for label: Label in [_title, _line]:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
		text.add_child(label)
	row.add_child(text)
	_delay.text = tr("Delay 5 min")
	_delay.pressed.connect(func() -> void: _orqwa.delay_planned_ride())
	_cancel.text = tr("Cancel ride")
	UiTheme.danger_button(_cancel)
	_cancel.pressed.connect(
		func() -> void:
			_confirm.dialog_text = tr(
				"The group ends for everyone in it. Friends who are not here yet learn of it only from you."
			)
			UiScale.popup(_confirm, Vector2i(460, 170))
	)
	for button: Button in [_delay, _cancel]:
		button.custom_minimum_size = Vector2(130, 40)
		button.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		row.add_child(button)
	_confirm.theme = UiTheme.build()
	_confirm.title = tr("Cancel this ride?")
	_confirm.ok_button_text = tr("Cancel ride")
	_confirm.cancel_button_text = tr("Keep ride")
	_confirm.dialog_autowrap = true
	_confirm.confirmed.connect(_call_off)
	add_child(_confirm)
	hide()


func _call_off() -> void:
	_orqwa.cancel_planned_ride(_id)
	_orqwa.group_leave()


## Shows `status` (`OrqwaApp.group_status()`), the ride's `organizer` being someone else for
## friends; hidden for a ride without a plan, and from the countdown on.
func show_status(status: Dictionary, organizer: String) -> void:
	var planned: Dictionary = status.get("planned", {})
	var phase: String = status.get("phase", "idle")
	visible = (
		not planned.is_empty()
		and phase not in ["idle", "countdown", "riding", "ended", "failed"]
		and not status.get("late", false)
	)
	if not visible:
		_confirm.hide()
		return
	_id = planned.get("id", "")
	var host: bool = status.get("host", false)
	var activity: String = planned.get("activity", "")
	_title.text = tr("Planned ride") if activity.is_empty() else activity
	var left: float = planned.get("left_s", -1.0)
	var overdue: bool = planned.get("overdue", false)
	_line.text = _when(host, overdue, left, organizer)
	_line.add_theme_color_override("font_color", UiTheme.WARNING_TEXT if overdue else UiTheme.MUTED)
	_delay.visible = host and planned.get("can_delay", false)
	_cancel.visible = host


func _when(host: bool, overdue: bool, left: float, organizer: String) -> String:
	if host and overdue:
		return tr("Everyone waits for you. Mark yourself ready to start, or take more time.")
	if left < 0.0:
		return (
			tr("Start when you're ready. Friends who are not can join late.")
			if host
			else tr("Waiting for %s to start the ride.") % organizer
		)
	var clock: String = PlannedTime.clock(roundi(Time.get_unix_time_from_system() + left))
	var text: String = tr("Starts by itself at %s, in %s.") % [clock, PlannedTime.countdown(left)]
	return text + " " + tr("Send friends the invitation now.") if host else text


## What a friend who was not ready at the start reads: nobody rides before the countdown ends.
static func late_line(status: Dictionary) -> String:
	var countdown: float = status.get("countdown_s", 0.0)
	if countdown > 0.0:
		return (
			TranslationServer.translate(
				"The ride starts in %d seconds. Get ready and join once it has."
			)
			% ceili(countdown)
		)
	return TranslationServer.translate(
		"Your friends are already riding. Get ready and join when you like."
	)
