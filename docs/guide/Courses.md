# Courses

Open **Courses** to choose a route or import your own. A prepared 3D course works offline.
For rides along a real video, see [Video courses](Video-courses.md).

## The sample course

**Twann – Chasseral** comes with velo^orbit: 20.4 km with 1,190 m of climbing in the Swiss Jura.
Open its card and press **Ride** to try it without importing anything.

## Import a course

1. Connect to the internet, then press **Import** on **Courses**.
2. Choose a GPX route, or a `.oqc` course file someone sent you.
3. Name the course and wait for preparation to finish.

A long course can take several minutes. **Cancel** stops preparation; importing the same
course again resumes it. A `.oqc` already contains the data needed to ride offline.

## World files

A world file (`.oqx`) is a complete 3D world built for velo^orbit, with one or more routes through
it. It looks exactly as it was made and needs no internet once it is ready to ride. velo^orbit opens
only world files from velo^orbit's makers; it refuses any other or changed file.

1. Press **Import** on **Courses** and choose the `.oqx` file.
2. Open the card marked **World** and select a route. The card shows the combined figures
   for all routes. The route list shows the distance, ascent and estimated time of each ride.
3. Press **Ride** on the route page. Use its back arrow to choose a different route in the world.

![Choose a route from a world](../images/worlds/route-list-en.png)

A world brings its own light, so **Time of day**, **Weather** and **Season** are not offered on
its routes. The course page shows the world's licence. Its routes keep the names their author
gave them and cannot be chosen for group rides. Importing a newer version of the same world
replaces the older one and keeps your recorded rides. To remove the world and all its routes,
press the bin beside the world's name on its route list and confirm.

### Paid worlds

Some worlds are sold, for example on ORQWA's shop; velo^orbit has no shop of its own. You buy one,
download its `.oqx` file and import it like any other world file. It is yours to ride on all your own devices: import the same file on each,
or sync it with your other devices like any course. It needs no activation and no internet. Its
licence, shown on its course page, is for your own use; please don't share the file.

## Find a course

Use the controls beside **Your courses**:

- **Search** by name or country.
- **Filters** narrows the list by progress, type, terrain, length or country. Choose
  **Type → World** to show world cards, or **3D** or **Video** for those courses.
  Choose **Progress → In progress** to show only courses with a saved position for your rider.
  Select a filter to turn it on or off. Its chip below the toolbar removes it too;
  **Clear filters** shows all courses again without deleting your saved positions.
- **Sort** orders courses by name, length, climbing, estimated time, date added or last
  ridden. The arrow reverses the order.
- **Group** puts similar courses together.

![Filtering the course library](../images/app/courses-filters.png)

Each 3D or video course card shows a map, distance, climbing and estimated riding time. Open it to see the
route and climbs, then choose your camera, difficulty, season, weather and time of day.
Press **Ride** when the course is ready.

You can visit another tab and return to **Courses** to find the same course and ride options,
even while it is loading. To choose a different course, press the back arrow beside its name,
press Escape or Back on the remote, or click **Courses** again while that tab is already open.

Under **Race against**, choose your best ride, a pacer or a recorded activity. See
[Ghosts and pacers](Ghosts-and-pacers.md) for the choices.

The pencil beside a 3D or video course name renames it or adds a video. The bin deletes the
course and keeps your recorded rides.

## Segments

Mark a sprint, climb or any stretch you want to time. Segments belong to the selected rider
and course. You can create and ride them offline.

1. Open the course and wait for the route to load.
2. Under **Segments**, press **Add segment** and enter a name.
3. Set **From** and **To**, or drag across the elevation profile. You can also click the start
   and end in order. Drag either end to adjust it, or drag the middle to move the whole stretch.
4. Press **Save**. The segment appears in light blue on the elevation profile and map.

![Two segments on a course](../images/app/course-segments.png)

To use a GPX track, press **From GPX…** and choose the file. The track must follow the course
in the riding direction. Check the name and endpoints velo^orbit fills in, then press **Save**.

Each segment shows its length, where it starts and your best time. Use the pencil to rename
it or change its endpoints. Use the bin to remove it. Times from earlier rides stay in
[Ride history](Ride-history.md) after you move or remove a segment.

## Ride a course the other way

On a course's page, set **Direction** in the ride options to **Reverse** to ride it from its
finish to its start, or to **Forward** to ride it the way it was made. This works for imported
courses and world routes; video courses always ride along their video. The map, elevation
profile and climbing figures turn round with it, and the course keeps its name.

Each direction has its own climbing figures, best times, segments and saved place. The course
file doesn't change. When you open the course again later, its page shows it forward, unless it
is still the course you last had open in reverse. A course ridden the other way gets its 3D
world built for each ride, even if you keep worlds. To add a video to a course, choose
**Forward** first.

## Continue another day

Save your place in a solo 3D or video course and ride the rest another day:

1. Before the finish, open **Ride settings** with the gear button and choose **Finish & save**.
2. When asked **Continue another day?**, choose **Yes** to save your place.
3. Next time, open the course marked **In progress** and press **Continue ride**.

**No** or closing the question keeps any earlier saved place. Find saved courses with
**Filters → Progress → In progress**.

The map and elevation profile show where you'll pick up. **From start** keeps your saved
place; **Reset progress** removes it without deleting your activities.

![Continuing a course](../images/continuation/course-detail-en.png)

Each session is a separate activity, with your video and ghost starting at the same place.
Only climbs and routes ridden from their start count towards time records; power efforts
still count.

Your place stays saved until you finish the course or reset it. Pauses, group rides,
workouts and discarded or simulated rides leave it unchanged. If the route changes,
you may need to start again.

## Share a course

Send the course's `.oqc` file by email, cloud storage or USB. The recipient opens it with
**Courses → Import**. For a video course, send the video too and keep both files together.

Find the files in your data folder's `courses` folder:

| System | Course folder |
|---|---|
| macOS | `~/Library/Application Support/Velorbit/courses` |
| Windows | `%APPDATA%\Velorbit\courses` |
| Linux | `~/.local/share/velorbit/courses` |
| Android | `Android/media/io.github.yumima.velorbit/Velorbit/courses` |

If you downloaded [map detail](Settings.md#map-detail),
open the course before sending it to include that detail. Use the same velo^orbit version on
both devices. Keep the course's map and terrain credits when sharing.

To keep your own devices up to date, see
[Syncing between devices](Syncing-between-devices.md).
