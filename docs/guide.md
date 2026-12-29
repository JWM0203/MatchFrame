# MatchFrame guide for football coaches

**MatchFrame 0.3.2** · [Windows x64 EXE](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.2/MatchFrame-0.3.2-windows-x64-setup.exe) · [Apple Silicon DMG](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.2/MatchFrame-0.3.2-macos-arm64.dmg) · [Project home](../README.md) · [中文手册](guide.zh-CN.md)

On Mac, use `Command` wherever this guide uses `Ctrl`, including when selecting multiple cards. Redo with `Shift + Command + Z`.

For a first session, try [tracking three players](#make-your-first-tracking-video) in a short passage of play. To work through a full recording, start with [reviewing goals and shots](#review-goals-and-shots).

| What you want to do | Where to start |
| --- | --- |
| Install the app, switch to English and load video | [First launch](#install-and-switch-to-english) |
| Check for releases, include Beta builds or install on exit | [Updates and privacy](#updates-and-privacy) |
| Show the passing triangle around a midfielder | [First tracking video](#make-your-first-tracking-video) |
| Save the build-up to a shot and trim the clip | [Tagging and trimming](#tag-and-trim-clips) |
| Organize moves by phase or hold a key frame | [Custom tags and groups](#custom-tags-and-groups) · [Timed freezes](#timed-freezes) |
| Add talking points for a match, phase, group or clip | [Present by phase](#present-by-phase) |
| Draw passing lanes or track a line of defenders | [Fixed drawings](#draw-on-a-frame) · [Live tracking](#track-players) |
| Set up a formation and rehearse a run | [Tactics board](#use-the-tactics-board) |
| Lead a team review or share clips | [Playlist](#present-a-playlist) · [Exports](#export-and-share) |
| Move to another computer or recover work | [Projects](#save-back-up-and-relink) · [Troubleshooting](#troubleshooting) · [Shortcuts](#keyboard-and-mouse-shortcuts) |

## Install and switch to English

Choose the package for your computer. Both installers include the models and runtime. You can analyze video offline without a MatchFrame account or server.

- **Windows x64.** Download the [EXE installer](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.2/MatchFrame-0.3.2-windows-x64-setup.exe). Windows 11 x64 with working Windows media components is recommended. In the Simplified Chinese installer, leave **创建桌面快捷方式** checked for a desktop shortcut. Click **安装** (Install), then **完成** (Finish). Open **MatchFrame 足球复盘** from the Start menu or desktop. The default location is `%LOCALAPPDATA%\Programs\MatchFrame`.
- **Mac with Apple silicon.** Download the [DMG](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.2/MatchFrame-0.3.2-macos-arm64.dmg), open it and drag MatchFrame into Applications. Eject the disk image and open MatchFrame from Applications. See [Mac build and test notes](macos.md) (in Chinese).
- **Windows portable.** Extract the entire [ZIP](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.2/MatchFrame-0.3.2-windows-x64.zip) to a new folder. Keep the `models` folder beside `MatchFrame.exe`. The portable and installed editions share projects and preferences for the same Windows account.

The Windows installer has no publisher signature. The Mac app is ad hoc signed and has not been notarized by Apple. Download from [the official release](https://github.com/JWM0203/MatchFrame/releases/tag/v0.3.2) and compare the package's SHA-256 hash with [SHA256SUMS.txt](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.2/SHA256SUMS.txt).

1. On the welcome screen, click the gear at the top right. If a project is already open, use the gear at the bottom left and select **常规** (General). In the **界面语言** (Language) row, choose **English**, then click **Save** (保存). The interface previews your choice. Simplified and Traditional Chinese are also available. Your own team names, titles and notes stay as entered.
2. Click **Open match video** or drop a local MP4 into the window. Wait while MatchFrame checks the source file. Bring your own footage. The release includes no match recording. Choose **Tactics board** to work without video.

### Updates and privacy

If you have an older version, save your work, quit the app and install 0.3.2 manually once. For future updates, open **Settings → Updates**. You can check immediately or change the preferences below and click **Save**.

| Preference | What happens |
| --- | --- |
| Release channel | Stable releases only by default. Include Beta to also see preview builds. Back up your project before trying a Beta. |
| Automatic checks | On by default. MatchFrame checks GitHub on launch at most once every 24 hours. A reminder lets you keep reviewing the match when an update is available. |
| Automatic updates | Off by default. When enabled, MatchFrame downloads the package in the background, checks the signed release information and verifies the file. It waits until you save your work and quit normally to install it. On Windows, hiding the window in the tray leaves the app running. Right-click the tray icon to quit. |

Automatic installation requires the Windows installer edition or a writable Mac app at `/Applications/MatchFrame.app` or `~/Applications/MatchFrame.app`. If you use the portable edition, installed elsewhere or see a verification error, download a fresh package from [Releases](https://github.com/JWM0203/MatchFrame/releases) and follow the installation steps above.

Update checks and downloads send ordinary requests to GitHub, which sees network information such as your IP address. MatchFrame keeps your videos, projects and notes on your computer. For offline use, leave automatic updates off and disable automatic checks.

### Choose a recording

For reliable playback and export, use a landscape H.264 MP4 with even dimensions, no rotation metadata and 8-bit SDR video. A 1920 × 1080 recording is a good starting point. Use mono or stereo AAC at 44.1 or 48 kHz, or a video without audio. Export a few seconds first and play back the result before preparing a full session.

If conversion is necessary, keep the original and start a new project with the converted copy. MatchFrame checks the source file when reopening a project. A new encode of the same match may fail that check.

## Make your first tracking video

![Three numbered rings and the Triangle action on the left](media/circle-three-en.webp)

1. In **Review**, find a passing move. Press `Space` when all three players are visible and separated. Use `,` and `.` to find the exact starting frame.
2. Choose **Live** at the top of the left toolbar. Press `P`, wait for the boxes, then click three players in order. You can also press `C` and click at each player's feet. Check that you have rings numbered 1, 2 and 3.
3. Keep **Duration** on **Auto** and click **Triangle**. As playback starts, check that each corner stays with the intended player. Click **Stop** at the end of the move to keep the tracking up to that point.
4. Pause within the section you just tracked. Press `V`, then click **Replay**. Drag the ends of the green bar above the timeline to trim the result. If a corner drifts, see [correcting a track](#adjust-a-finished-track).
5. With the playhead inside the track, check that there is no separate gold in/out selection. Click **Export → Review MP4**, check the duration, and use a new filename. Play the file back. Check both ends of the move and any point where the players cross.

To show the pass into the triangle, finish tracking first. Move back to the start of that pass, press `I`, then move to the end of your explanation and press `O`. Export **Review MP4** again. The video now includes the build-up, with the triangle visible only during the green interval.

## Tag and trim clips

![Review timeline with a selected interval](media/trim-en.webp)

**Review** puts drawing tools on the left, the recording in the center, clips on the right and playback controls at the bottom. A clip has a start, a key moment and an end. Click its card to jump to the key moment. The time on either side gives the move context when you play or export the clip.

Click the speed value in the lower controls to cycle through 0.5×, 0.75×, 1×, 1.5× and 2×. The speaker button toggles mute when an audio track is present.

### Tag a moment during playback

| Default control | Action in a new project | Default coverage |
| --- | --- | --- |
| `1`, `2`, `3`, `4` | Pass, Shot, Tackle, Set piece | 6 seconds before, 4 after |
| **+** beside **Tag event** | Goal | 15 seconds before, 6 after |
| Other choices under **+** | Transition, Press, Defense | 6 seconds before, 4 after |
| `M` | Pause and save a still | Return to a frame for discussion |

For a shot at 20:30 in the recording, press `2` as the player strikes the ball. Playback continues. You now have a clip from about 20:24 to 20:34. Times refer to the video clock. Clips stay within the source recording.

Open **Settings → Clips** to change the labels and time windows of the first four actions and Goal. Set 0–120 seconds before and 1–120 seconds after. These settings apply to new clips. Edit existing clips individually. Use **Settings → Match** for the project name, teams, score and pitch dimensions.

### Custom tags and groups

To review cutbacks from the left, create a group called “Left wing” and a tag called “Cutback”. You can then use the same tag for a cutback on the right.

1. In the right panel of **Review**, select **Attack → + Group**. Enter “Left wing” and click **Create group**. **Defense** and **Transition** each have their own groups too.
2. Pause on the pass. Click **+ New tag**, enter “Cutback”, set **Before** to 8 seconds and **After** to 4 seconds, then click **Create and tag**. The first clip appears immediately under **Attack → Left wing**.
3. For the next cutback, press `5` to reuse the **most recently created** tag in this project. If there are no custom tags yet, `5` opens the creation dialog. Older tags remain available under **+** beside **Tag event**.
4. Choose **Attack → All groups** to see the entire attack phase. Click **All** in the phase row to see every phase. **Select the group before tagging.** New clips and freezes inherit the current group. Creating one with the phase set to **All** leaves it unassigned.

To organize an existing clip, select its card and click it again. Choose a destination under **Phase** and save. To move several at once, `Ctrl`-click the cards in **Review**, click **Group**, then select a phase or a group within it. **Unassigned** clears the assignment and keeps the clips.

### Timed freezes

To show the space available before a pass, pause just before the ball leaves the player's foot. Click the seconds beside **Freeze**, choose 5 seconds, then click **Freeze** or press `M`. The initial duration is 3 seconds. Pick 1, 2, 3, 5 or 10 seconds, or use **Custom** for any whole number from 1 to 30.

To change a single freeze, select its card, click it again, adjust **Freeze duration** and save. Pressing `M` on an existing freeze also opens the editor. Move back a few seconds and press `Space` to check the result. During normal playback and presentations, the picture holds and the sound pauses. Playback resumes automatically. Press `Space` during the hold to continue early.

**Before** and **After** determine how much of the recording the clip includes. **Freeze duration** adds viewing time at one frame. If you draw an arrow on that frame, **Review MP4** adds the freeze duration only once.

### Select an exact range

1. Pause on the first frame you want to keep and press `I`. Pause on the last frame and press `O`. That last frame is included. If only one boundary remains, check that the end follows the start.
2. Drag either gold edge on the lower timeline to fine-tune the range. Use **Match** and **Clips** to change the timeline scale. The **×** beside the selection clears it.
3. To create a card, place the playhead on the key moment and click **Save clip**. To go straight to a file, keep the range selected and pick an MP4 option under **Export**.

### Edit an existing clip

Click a card to select it. **Click the same selected card again** to open **Edit clip**. Set the name, action, team, player number, outcome and notes. The time fields use seconds. The start may equal the key moment, and the end must come after it.

To use the timeline to recut an existing event, select the card first. While paused, mark `I` and `O`. Click that same selected card again, choose **Use selection**, check the key moment, then **Save**. Selecting another card clears the temporary range.

## Review goals and shots

1. Open a full recording and click **Scan match**. MatchFrame looks for goals and shots locally, combining visual event detection with scoreboard changes. You can pause, resume or cancel the scan. When it finishes, hover over **Scan match** for the latest summary and elapsed time.
2. If the first pending card is already highlighted, it is ready to review. Otherwise choose **Pending** and select a card. Click **Replay** below the list. Playback starts at the clip's beginning and returns to the key moment at the end.
3. Review the move before recording your decision.

| What you see | What to do |
| --- | --- |
| The action and timing are right | Click **Confirm goal** or **Confirm shot**. The next visible pending clip opens automatically if one remains. |
| A real event with the wrong label or time | Click the selected card again, correct the action, key moment and boundaries, then click **Confirm & save**. |
| A duplicate replay or a false alarm | Click **Dismiss**. Press `Ctrl + Z` immediately to undo a mistake. |
| A missed shot or goal | Find the strike or goal in the recording. Press `2` or choose **+ → Goal** to add it manually. |

**Visual detection** comes from the football event model. **Score change** comes from a change on the scoreboard. Scoreboards can update late, so check the preceding play. The scoreboard aid works best when both scores are single digits and the display stays in one place along the top or bottom of the picture. Check distant views, occlusions, rebounds and replays carefully.

A nearby goal candidate takes priority over a shot from the same attack. **Count shots manually before reporting match statistics.** Rescanning keeps existing clips and edits and tries to skip nearby candidates you have already handled. The player detection tier has no effect on the event model.

### Find a particular player's shots

When the project contains scan results, click **Goal**, **Shot** or **Pending** to filter the list. Click the active filter again to clear it. Use the funnel menu for other actions or a project with only manual tags. Press `Ctrl + F` to search actions, teams, numbers or notes. Filters and search work together. Choose **Shot**, then search for `#17` to find clips tagged with number 17. Press `Esc` to leave search.

Hold `Ctrl` and click cards to select several. Click again with `Ctrl` to remove a card from the selection. Use **Add all** to put the selection on the playlist, or export that subset directly. Changing the filter or search text clears the multi-selection. **Delete selected** removes those events.

## Draw on a frame

![Pass and run arrows on a paused frame](media/static-en.webp)

Use **Fixed** to explain a decision at a precise instant. Pause before the pass, ring the available receivers, and show the passing lane and support run. The drawing belongs to that frame. Gold dots on the timeline help you find annotated frames again.

| What to draw | How |
| --- | --- |
| Rings, a line between players or a triangle | Press `C` and click near each player's feet or drag out a ring. Select multiple players for **Link**, or exactly three for **Triangle**. Click **Done** to keep only the rings. |
| Straight line, pass or run | Choose **Line**, `A` or `D` and drag from start to finish. Select a curved arrow and drag the gold middle handle to bend it. |
| Area, field of view or text | Press `R` and drag an area, `S` and drag a viewing angle, or `T` and click where you want the text. |
| Polygon or numbered marker | Under **…**, choose **Polygon**, click at least three corners, then double-click or press `Enter`. Use **Player feet** for a player marker and double-click it to edit the label. |

Press `V` to select and move a shape or its endpoints. The floating toolbar adjusts line width, opacity and the angle of a field of view. Click the color swatch to cycle colors or right-click it to choose. Use `Ctrl + C` and `Ctrl + V` to copy and paste a drawing. For a player marker, use **Duplicate player** on its toolbar.

Press `E` to erase, or `Delete` to remove the selected object. The eye hides or shows drawings. The bin clears drawings on the current frame. Undo with `Ctrl + Z`. Choosing a fixed tool such as Pass or Text returns you to Fixed mode.

## Track players

![A tracked triangle narrows as the players move](media/live-en.gif)

### Pick players

In **Live**, press `C` to click at a player's feet or drag a ring. Press `P` to pause, detect people and select their boxes. You can mix both methods. A hand-drawn ring gives MatchFrame a location to match against a detected person. If it encloses two players, move it closer to your target or choose a clearer starting frame.

| Selected | Click | Result |
| --- | --- | --- |
| 1 player | **Track** | A ring follows the player's feet. A beam is also available. |
| 2–8 players | **Link** | A moving line joins the players in selection order. Try it on a back line. |
| Exactly 3 players | **Triangle** | Each corner follows a different player as the shape changes. |

Click a ring again to leave it out of this group while keeping the drawing. Click **Rings only** or press `Esc` during selection to finish. Reuse old rings with `C` or `V`. After picking one, use **All** when available to select the frame's rings in drawing order. Switching between Fixed and Live preserves selected rings and cancels a track still being computed.

### Choose a detection model

Open **Settings → General → Detection model tier**. A fresh installation defaults to **Accurate · Medium**, which checks the full frame and four overlapping tiles. Try it for small players or crowded views. **Fast · Nano** looks at the full frame once and is useful for repeated selections.

If a player near the touchline is missing, turn off **Prefer players on grass** or switch **Pitch** to **All** during detection. Referees and coaches may appear too. The detector locates people. Tracking then matches local image details across frames. Check team, number and identity yourself, especially after an obstruction.

### Control duration and stopping

| Goal | Steps |
| --- | --- |
| Track during playback | Keep **Auto**. Tracking moves forward from the current frame and stops at a detected camera cut, loss of the target or the end of the recording. `Space` pauses or resumes. |
| Keep part of a move or start over | Click **Stop** to retain the part up to the current position. During tracking, `Esc` discards this attempt and returns to the selection frame. |
| Use a fixed duration | Before starting, click **Auto** under **Duration** and choose 3, 5 or 10 seconds. Press `Space` during processing to play once ready, or press again to cancel queued playback. A cut or lost player can still end the track early. |
| Track to the end of a range | Set `I` and `O`, move back inside the selection with time left before the end, and choose **Clip** for duration. Tracking begins at the current frame and runs toward the out point. |

### Adjust a finished track

Pause where the track is visible, choose **Live** and press `V`. A magnified green duration bar appears above the timeline. If several tracks overlap, click the layer counter to cycle through them. For one player, switch between **Ring** and **Beam**. Use **Replay** to check the current layer or **Remove** to delete it. Immediately after converting rings into a track, `Ctrl + Z` restores the rings.

**Change the range.** Drag either end of the green bar above the timeline. The left end can go back as far as the original starting frame. Extending the right end beyond the processed footage requests more tracking. After a camera cut or lost target, select players again in the new shot.

**Correct a position.** Pause where the marker drifts and drag its foot point to the right place. Replay the neighboring frames. If a marker has followed someone else for much of the move, trim away that part or remove the layer and start again where the players are clearly separated.

## Use the tactics board

![Positions, runs and space on the board](media/board-final-en.webp)

Choose **Tactics board** from the welcome screen for an independent board. For a board linked to video, pause on a frame in **Review** and open **Board** at the top.

1. **Set up the players.** Use **+ Blue**, **+ Red** and **+ Ball**. On an empty board, **Formation** places both sides in a 4-3-3 and adds a ball. Double-click a player to change the team color, number or label.
2. **Bring players over from video.** In **Review → Fixed**, press `P` and wait for boxes. Click **Board** in the detection controls to put all current candidates on the board. Remove sideline staff and any other unwanted people. For individual markers use **… → Player feet**. Regular rings are drawings.
3. **Rehearse a move.** Moving a linked player in **Start positions** also updates the foot marker on the video frame. To preserve the original positions, switch to **Runs** before dragging players to their destinations. Click **Play** or press `Space`. Switch back to **Start positions** to compare. Use **Reset** to return the planned positions to the starting formation.
4. **Share a diagram.** Display the positions or runs you want and click **Export board** to save a PNG.

### Calibrate a video frame

Use **Settings → Match** to check the pitch size first. The default is 105 × 68 meters. Pause where several pitch markings can be clearly identified. Open **Board** and click **Calibrate**.

1. Click an intersection of pitch lines on the ground in the video, then click the same point on the overhead pitch. The corners of the penalty area and the points where its edges meet the goal line are useful landmarks.
2. Repeat until you have four pairs spread across the visible pitch. Avoid collinear points. The map snaps to landmarks. Hold `Alt` to bypass snapping. Use **Back** to correct the previous point.
3. Check the pairs and click **Apply**. Confirm that the projected players land in the expected parts of the pitch.

Calibration belongs to the current still. Recalibrate after the camera moves. Changing pitch dimensions clears prior calibration and keeps the positions as an illustration. Avoid using uncalibrated positions for distance measurements.

## Present a playlist

Use bookmarks to choose your own order, or [present by phase](#present-by-phase) directly from your tagged clips.

1. Click the bookmark beside a card to add or remove it. Alternatively, `Ctrl`-click several cards and choose **Add all**.
2. Open **Playlist**, select **Saved** and choose **All** in the phase row. Drag cards or use the move buttons to reorder them. Removing an item from the playlist keeps the original event.
3. Click **Play playlist**. Playback starts at the beginning of the first clip. When it reaches a key moment with a fixed drawing or player foot marker, it pauses for discussion. Press `Space` to continue. A tracking layer alone does not trigger this pause.
4. Use the arrow keys or `Page Up` and `Page Down` to change clips. Press `Esc` to leave focus view. To prepare a planned pause, click an event card in Review and draw on its exact key frame.

### Present by phase

**Playlist** shares the phases and groups you created in **Review**. With no bookmarks, you can start with the manually tagged and confirmed clips in time order. When you have bookmarks, choose **All** beside **Playlist order** for that chronological list or **Saved** for the clips you bookmarked in your chosen order. To rearrange the bookmarks, choose **Saved**, then select **All** in the phase row below.

Check the upper-left corner of each thumbnail for **Video** or **Still**. The latter includes the hold duration in seconds. Cards show the first line of the clip note. Hover over a card to read the full note.

| What to discuss | Where to write it in Playlist |
| --- | --- |
| The whole match | Select **All** in the phase row, then click **Overall**. Record one thing to keep doing or improve. |
| A phase of play | Choose **Attack**, **Defense** or **Transition**, keep **All groups** selected and click **Phase note**. |
| A group | Choose **Attack → Left wing**, for example, and click **Group note** to describe a recurring problem with support runs. |
| A single moment | Select a video or freeze card, click it again and enter **Clip notes** about that decision. |

Click **Save** after writing each note. Switch between the phases and groups to read the corresponding notes. **Play playlist** starts at the first clip in the current list. To present just the moves down the left, select **Left wing** before pressing play. If the list looks empty, check whether you are viewing only bookmarks or still have pending clips to confirm.

## Export and share

![Review MP4, clean video, category export and other output choices](media/output-en.webp)

Open **Export** at the top right. Video exports require the linked source. Wait for tracking to finish and give each single-file export a new name. Video outputs are re-encoded. Your recording stays in place.

| Format | What you get |
| --- | --- |
| **Review MP4** | One continuous video with drawings and tracking. The app uses a complete `I`/`O` range first, then the current tracking layer under the playhead, then the current event. |
| **Clip MP4** | One video without drawings. It uses the complete in/out range first, then the current event. |
| **Clips by type MP4** | One clean video per event, organized by category, plus a timing index. |
| **Frame PNG** | The current frame. The eye button controls whether drawings appear. |
| **Board PNG** | The current formation or runs, available from the board. |
| **Events CSV** | All events in the project in time order, including action, team, number, timing, playlist order and notes. List filters do not limit this table. |
| **Backup** | An editable `.mfcase` with annotations and saved stills. Keep the original video separately. |

**Other drawings** defaults to 2 seconds. Choose **None**, 1, 2, 3 or 5 seconds. In **Review MP4**, this applies to frames with fixed drawings or player foot markers. A freeze marked with `M` keeps its own duration even when you choose **None**. A frame with both a drawing and a freeze pauses only once. The extra time is silent. Tracking alone does not create holds. The eye button affects the preview and Frame PNG. Use **Clip MP4** for clean video.

**Events CSV** also includes the clip type, phase, group, freeze duration and coaching notes at each level. Check the notes before sharing the table.

### Export just the goals

1. In **Review**, clear the search field and select **All** in the phase row, then choose **Goal** above the list or in the funnel menu. Check for false alarms and missing goals. For a smaller set, `Ctrl`-click the cards you want.
2. Open **Export → Clips by type MP4**. Check the scope, total and pending count. **Pending clips within the chosen scope will be exported.**
3. Choose a parent folder. Open the new `比赛切片` (match clips) folder and inspect `进球` (goals) and `片段索引.csv` (clip index). The index lists files, categories, start times, key moments, end times and review status. Another export to the same location gets a numbered folder.

In **Review**, the batch includes visible clips that match the phase, group, action and search filters. A multi-selection narrows that set further. With all filters cleared and no multi-selection, the batch contains all events. Clicking a single card for playback leaves the batch scope unchanged. To export just that event as a batch, `Ctrl`-click it and check that the count is one.

In **Playlist**, batch export numbers clips in the order shown, including any phase or group filter. Files are organized into folders by action. For annotated clips, use **Review MP4** one range at a time.

## Save, back up and relink

Click the project name at the top left or press `Ctrl + O` for **Files**. Open a project, browse **Recent**, choose **Show folder**, relink a source or make a backup. Reopening the same video path reuses a matching recent project if its file is still available. Removing an entry from Recent leaves the project on disk.

On Windows, look in `%LOCALAPPDATA%\MatchFrame`. On Mac, open `~/Library/Application Support/MatchFrame` using **Finder → Go → Go to Folder**.

| Within that folder | Contents |
| --- | --- |
| `Projects` | Default folder for new `.mfcase` project files |
| `settings.json` | Interface, detection, window and update preferences |
| `recent.json` | Recently opened projects |

MatchFrame saves automatically. Press `Ctrl + S` and check for **Saved** at the top before moving your work. For another computer, choose **Back up** and copy both the backup and the original recording. Open the backup on the other computer. If it says **Unlinked**, use **Relink video** and pick the same source file. With the backup alone you can inspect saved stills and notes. Full playback and video export require the source.

Projects may include source paths, player details and notes. Review these before sharing a project externally. Some file and folder names, CSV headers and export labels remain in Chinese even with the interface set to English.

Under **Settings → General**, choose whether to reopen the last project. Windows also lets you show a taskbar button or minimize to the tray on close. Closing the window exits by default. With tray mode enabled, use the tray icon to restore the window or right-click it to exit. Save and exit fully before upgrading. Uninstalling keeps projects, source recordings and personal settings.

## Troubleshooting

| Symptom | First checks |
| --- | --- |
| A video fails to open or export | Check the [recording format](#choose-a-recording) and, on Windows, the system media components. Try a short range, a writable folder and a new filename. |
| No Triangle option | Select exactly three players in one frame. Look for three numbered rings. Choose Live for tracking. |
| No boxes or the model fails to load | Try a clearer frame, Accurate and All. With the portable build, extract the entire ZIP and keep the runtime and model files in `models`. |
| Tracking stops early or swaps players | Look for a cut, an obstruction, similar shirts or a player leaving the frame. Trim the track and restart where the players separate. |
| The Review MP4 is longer or shorter than expected | Check the gold range, the active green track and drawing holds. Also check the duration on each still. |
| Clips seem to have disappeared | Return to **Review**, clear search and select **All actions**. Select **All** in the phase row too. |
| The project is open in another window | Check the tray and any installed or portable instances. Save and close the original window first. |
| The status says Unsaved | Keep the window open. Check write access and available storage, press `Ctrl + S` again and confirm that saving succeeds before exiting. |

For unresolved issues, include your MatchFrame version, operating system version, video properties, timestamp, steps and observed behavior in a [GitHub issue](https://github.com/JWM0203/MatchFrame/issues). Remove personal details and local paths. Share only footage you have permission to publish. The heart at the top right opens optional support via Alipay or WeChat Pay.

## Keyboard and mouse shortcuts

Press `F1` for the in-app list. If shortcuts stop working, finish text entry or close the active dialog first.

| Control | Action |
| --- | --- |
| `Ctrl + O`, `Ctrl + S`, `Ctrl + F` | Files, save, search clips |
| `Space`, `,`, `.` | Play or pause, previous frame, next frame |
| `←`, `→` or `Page Up`, `Page Down` | Skip five seconds in Review or change clips in Playlist |
| `1`–`4`, `M` | Tag an action, freeze a frame |
| `5` | In Review, reuse the latest custom tag or create your first one |
| `I`, `O` | Set in and out points |
| `C`, `P`, `V` | Ring or pick, detect, select and adjust |
| `A`, `D`, `R`, `S`, `T` | Pass, run, area, field of view, text |
| `E`, `Delete` or `Backspace` | Erase, delete the selected object |
| `Ctrl + Z`, `Ctrl + Y` or `Ctrl + Shift + Z` | Undo, redo |
| `Ctrl + C`, `Ctrl + V` | Copy and paste a drawing |
| `Ctrl`-click a card | Toggle membership in a multi-selection |
| Scroll, drag with the middle button, double-click empty space with Select | Zoom, pan, reset |
| `F`, `Esc` | Toggle focus view, leave the current operation. During tracking, `Esc` discards the current attempt. |
