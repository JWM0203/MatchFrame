//! Presentation-only strings. Store the original event keys in project data.
use std::borrow::Cow;
use std::cell::Cell;

#[derive(Clone, Copy, Default, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub(super) enum Language {
    #[default]
    Zh,
    En,
    Tw,
}

thread_local! {
    static CURRENT: Cell<Language> = const { Cell::new(Language::Zh) };
}

pub(super) fn set_language(lang: Language) {
    CURRENT.set(lang);
}

pub(super) fn language() -> Language {
    CURRENT.get()
}

// One row per label, with both translations next to the original.
#[rustfmt::skip]
pub(super) fn tr(s: &str) -> &str {
    let lang = language();
    if lang == Language::Zh {
        return s;
    }
    let (english, traditional) = match s {
        // Software updates
        "更新" => ("Updates", "更新"),
        "更新通道" => ("Update channel", "更新通道"),
        "正式版" => ("Stable", "正式版"),
        "正式版 ＋ Beta" => ("Stable + Beta", "正式版 ＋ Beta"),
        "自动检查更新" => ("Check automatically", "自動檢查更新"),
        "启动时检查 GitHub，每 24 小时最多一次" => ("Check GitHub on launch, at most once every 24 hours", "啟動時檢查 GitHub，每 24 小時最多一次"),
        "自动更新" => ("Automatic updates", "自動更新"),
        "后台下载并校验，完全退出后安装" => ("Download and verify in the background. Install on full exit.", "背景下載並驗證，完全退出後安裝"),
        "请到 GitHub 发布页手动更新" => ("Update manually from GitHub releases", "請到 GitHub 發布頁手動更新"),
        "请先开启自动检查更新" => ("Enable automatic checks first", "請先開啟自動檢查更新"),
        "版本检查" => ("Version check", "版本檢查"),
        "正在检查更新" => ("Checking for updates…", "正在檢查更新"),
        "已是最新版本" => ("Up to date", "已是最新版本"),
        "更新检查或下载失败" => ("Update check or download failed", "更新檢查或下載失敗"),
        "安装失败，请手动更新" => ("Install failed. Update manually.", "安裝失敗，請手動更新"),
        "发现新版本" => ("New version", "發現新版本"),
        "正在下载" => ("Downloading", "正在下載"),
        "退出后安装" => ("Install on exit", "退出後安裝"),
        "GitHub 发布页" => ("GitHub releases", "GitHub 發布頁"),
        "取消更新" => ("Cancel update", "取消更新"),
        "检查更新" => ("Check now", "檢查更新"),
        "下载更新" => ("Download update", "下載更新"),
        "保存后应用更新设置" => ("Save to apply update settings", "儲存後套用更新設定"),
        "查看更新" => ("View update", "查看更新"),
        "关闭提醒" => ("Dismiss reminder", "關閉提醒"),

        // Coaching and timed stills
        "进攻" => ("Attack", "進攻"),
        "转换" => ("Transition", "轉換"),
        "战术分组" => ("Phase", "戰術分組"),
        "未分组" => ("Unassigned", "未分組"),
        "分组" => ("Group", "分組"),
        "全部小组" => ("All groups", "全部小組"),
        "＋ 小组" => ("+ Group", "＋ 小組"),
        "新建小组" => ("New group", "新增小組"),
        "创建小组" => ("Create group", "建立小組"),
        "小组名称" => ("Group name", "小組名稱"),
        "小组名称为空、重复或太长" => ("Use a unique group name of 1–24 characters", "小組名稱為空、重複或太長"),
        "自定义" => ("Custom", "自訂"),
        "自定义标记" => ("Custom tag", "自訂標記"),
        "＋ 自定义标记" => ("+ New tag", "＋ 自訂標記"),
        "标记名称" => ("Tag name", "標記名稱"),
        "创建并标记" => ("Create and tag", "建立並標記"),
        "标记名称为空、重复或太长" => ("Use a unique tag name of 1–24 characters", "標記名稱為空、重複或太長"),
        "自定义标记数量已达上限" => ("Tag limit reached", "自訂標記數量已達上限"),
        "前留" => ("Before", "前留"),
        "后留" => ("After", "後留"),
        "视频" => ("Video", "影片"),
        "书签" => ("Saved", "書籤"),
        "先在复盘台标记片段" => ("Tag a clip in Review first", "先在複盤台標記片段"),
        "总评" => ("Overall", "總評"),
        "大组点评" => ("Phase note", "大組點評"),
        "小组点评" => ("Group note", "小組點評"),
        "片段点评" => ("Clip notes", "片段點評"),
        "写下讲评要点" => ("Add talking points", "寫下講評要點"),
        "定格时长" => ("Freeze duration", "定格時長"),
        "其他图示停留" => ("Other drawings", "其他圖示停留"),
        "点击回看，再次点击编辑" => ("Click to view, click again to edit", "點擊回看，再次點擊編輯"),
        // Teams and event labels
        "蓝队" => ("Blue", "藍隊"),
        "白队" => ("White", "白隊"),
        "射门" => ("Shot", "射門"),

        // Player selection
        "请等待当前帧加载" => ("Wait for the frame to load", "請等待影格載入"),
        "识别服务不可用，已保留圈选" => ("Detection unavailable. Your selection is safe", "辨識服務不可用，已保留圈選"),
        "匹配" => ("Match", "配對"),
        "取消" => ("Cancel", "取消"),
        "取消跟随，保留圈选" => ("Cancel tracking and keep the rings", "取消跟隨，保留圈選"),
        "跟随" => ("Track", "跟隨"),
        "让脚环跟随这名球员" => ("Track this player with a ring", "讓腳環跟隨這名球員"),
        "连线" => ("Link", "連線"),
        "按选人顺序连线，跟随球员移动" => ("Connect players in order and track them", "按選人順序連線，跟隨球員移動"),
        "在当前帧按选人顺序连线" => ("Connect players in order on this frame", "在目前影格按選人順序連線"),
        "三角" => ("Triangle", "三角"),
        "三角区域随三人站位变化" => ("Track the triangle as the three players move", "三角區域隨三人站位變化"),
        "在当前帧画三角区域" => ("Draw a triangle on this frame", "在目前影格畫三角區域"),
        "全选" => ("All", "全選"),
        "按绘制顺序选中这一帧的所有圈" => ("Select every ring on this frame in drawing order", "按繪製順序選取這一格的所有圈"),
        "只画圈" => ("Rings only", "只畫圈"),
        "完成" => ("Done", "完成"),
        "保留画圈，结束选取　Esc" => ("Keep the rings and finish selecting  Esc", "保留畫圈，結束選取　Esc"),
        "保留已跟随的部分，Esc 放弃" => ("Keep tracked frames. Press Esc to discard", "保留已跟隨的部分，Esc 放棄"),
        "一组最多 8 人，请先完成这组" => ("Up to 8 players per group. Finish this group first", "一組最多 8 人，請先完成這組"),
        "请选择 1 到 8 个圈" => ("Select 1 to 8 rings", "請選擇 1 到 8 個圈"),
        "圈选已变化" => ("Selection changed", "圈選已變化"),
        "请重新选择圈" => ("Select the rings again", "請重新選擇圈"),
        "没找到球员，请把圈移到球员身上" => ("No player found. Move the ring onto a player", "沒找到球員，請把圈移到球員身上"),
        "有两名球员，请把圈移近要跟随的人" => ("Two players in the ring. Move it closer to your target", "有兩名球員，請把圈移近要跟隨的人"),
        "与另一圈选中了同一人，请调整后重试" => ("This player is already selected. Adjust the ring and try again", "與另一圈選取了同一人，請調整後重試"),
        "请选择对应人数" => ("Select the required number of players", "請選擇對應人數"),
        "圈选已变化，原图已保留" => ("Selection changed. Original drawing kept", "圈選已變化，原圖已保留"),
        "请重新跟随" => ("Start tracking again", "請重新跟隨"),

        // Dialogs, files and shortcuts
        "录像与工程" => ("Files", "影片與專案"),
        "导出" => ("Export", "匯出"),
        "设置" => ("Settings", "設定"),
        "编辑片段" => ("Edit clip", "編輯片段"),
        "场上对象" => ("Objects", "場上物件"),
        "画面文字" => ("Text", "畫面文字"),
        "快捷键" => ("Shortcuts", "快速鍵"),
        "画笔与颜色" => ("Drawing tools", "畫筆與顏色"),
        "离开复盘台" => ("Leave review", "離開複盤台"),
        "打开录像" => ("Open video", "開啟影片"),
        "打开工程" => ("Open project", "開啟專案"),
        "MatchFrame 工程" => ("MatchFrame project", "MatchFrame 專案"),
        "空白战术板" => ("Tactics board", "空白戰術板"),
        "示例" => ("Demo", "範例"),
        "工程位置" => ("Show folder", "專案位置"),
        "重新关联原片" => ("Relink video", "重新連結原片"),
        "备份工程" => ("Back up", "備份專案"),
        "最近打开" => ("Recent", "最近開啟"),
        "从最近列表移除，保留文件" => ("Remove from list and keep file", "從最近開啟的清單移除，保留檔案"),
        "图示停留" => ("Hold drawings", "圖示停留"),
        "无" => ("None", "無"),
        "战术板 PNG　·　站位或跑位方案" => ("Board PNG  ·  Formation or runs", "戰術板 PNG　·　站位或跑位方案"),
        "工程备份　·　含定格，不含原片" => ("Backup  ·  Includes stills, excludes source video", "專案備份　·　含定格，不含原片"),
        "当前画面 PNG　·　未显示图示" => ("Frame PNG  ·  Drawings hidden", "目前畫面 PNG　·　未顯示圖示"),
        "当前画面 PNG　·　含图示" => ("Frame PNG  ·  With drawings", "目前畫面 PNG　·　含圖示"),
        "讲评 MP4　·　图示与跟随" => ("Review MP4  ·  Drawings and tracking", "講評 MP4　·　圖示與跟隨"),
        "选段 MP4　·　原片，不含图示" => ("Clip MP4  ·  Original video, no drawings", "選段 MP4　·　原片，不含圖示"),
        "分类切片 MP4" => ("Clips by type MP4", "分類切片 MP4"),
        "事件表 CSV" => ("Events CSV", "事件表 CSV"),
        "讲评清单" => ("Playlist", "講評清單"),
        "已选" => ("Selected", "已選"),
        "当前筛选" => ("Filtered", "目前篩選"),
        "全部" => ("All", "全部"),
        "　请先选段" => ("  Select a clip first", "　請先選段"),
        "项目名" => ("Project name", "專案名稱"),
        "比分" => ("Score", "比分"),
        "指定球场尺寸" => ("Pitch dimensions", "指定球場尺寸"),
        "片段设置　　　动作　　　　　　　　　前留　　　 后留" => ("Clip settings       Action                   Before        After", "片段設定　　　動作　　　　　　　　　前留　　　 後留"),
        "前 " => ("Before ", "前 "),
        " 秒" => (" s", " 秒"),
        "后 " => ("After ", "後 "),
        "快速 · Nano" => ("Fast · Nano", "快速 · Nano"),
        "质量 · Medium" => ("Quality · Medium", "品質 · Medium"),
        "优先草坪" => ("Prefer players on grass", "優先草地"),
        "恢复上次工程" => ("Reopen last project", "重新開啟上次專案"),
        "在任务栏显示" => ("Show in taskbar", "在工作列顯示"),
        "系统托盘不可用，保留任务栏入口" => ("Tray unavailable. Taskbar stays visible", "系統匣無法使用，保留工作列圖示"),
        "关闭窗口时保留在系统托盘" => ("Minimize to tray on close", "關閉視窗時縮小到系統匣"),
        "　·　离线" => ("  ·  Offline", "　·　離線"),
        "保存" => ("Save", "儲存"),
        "请填写名称" => ("Enter a name", "請填寫名稱"),
        "无法更新任务栏，请确认系统托盘可用后重试" => ("Taskbar update failed. Check the system tray and try again", "無法更新工作列，請確認系統匣可用後重試"),
        "球场尺寸已更改，原站位保留为示意，请重新校准" => ("Pitch size changed. Recalibrate to restore precise positions", "球場尺寸已更改，原站位保留為示意，請重新校準"),
        "片段名称" => ("Clip name", "片段名稱"),
        "动作　" => ("Action  ", "動作　"),
        "待定" => ("Unset", "待定"),
        "成功" => ("Success", "成功"),
        "失败" => ("Failed", "失敗"),
        "球队　　" => ("Team    ", "球隊　　"),
        "球员号码" => ("Player no.", "球員號碼"),
        "起点（秒）　　　　关键时刻　　　　  终点（秒）" => ("Start (s)                Key moment                End (s)", "起點（秒）　　　　關鍵時刻　　　　  終點（秒）"),
        "备注" => ("Notes", "備註"),
        "删除片段" => ("Delete clip", "刪除片段"),
        "使用当前选区" => ("Use selection", "使用目前選區"),
        "确认并保存" => ("Confirm & save", "確認並儲存"),
        "请检查名称与起止时刻" => ("Check the name and start and end times", "請檢查名稱與起止時刻"),
        "红队" => ("Red", "紅隊"),
        "球" => ("Ball", "球"),
        "待确认" => ("Pending", "待確認"),
        "号码或名牌" => ("Number or label", "號碼或名牌"),
        "添加" => ("Add", "新增"),
        "静态直线" => ("Fixed line", "靜態直線"),
        "播放或暂停" => ("Play or pause", "播放或暫停"),
        "空格" => ("Space", "空白鍵"),
        "前后帧" => ("Step by frame", "前後影格"),
        "短跳或切换讲评" => ("Skip or switch playlist clips", "短跳或切換講評"),
        "快捷标记" => ("Tag event", "快速標記"),
        "起点、终点、定格" => ("In, out, freeze", "起點、終點、定格"),
        "传球、跑位、圈人、识别" => ("Pass, run, ring, detect", "傳球、跑位、圈人、辨識"),
        "区域、视野、文字" => ("Area, view, text", "區域、視野、文字"),
        "移动、修正脚点" => ("Move or adjust feet", "移動、修正腳點"),
        "V　拖动" => ("V  Drag", "V　拖曳"),
        "擦除、删除" => ("Erase, delete", "擦除、刪除"),
        "撤销、重做" => ("Undo, redo", "復原、重做"),
        "复制、粘贴图形" => ("Copy, paste drawings", "複製、貼上圖形"),
        "选择多段" => ("Select multiple clips", "選擇多段"),
        "Ctrl ＋ 点击" => ("Ctrl + Click", "Ctrl ＋ 點選"),
        "缩放、平移、复位" => ("Zoom, pan, reset", "縮放、平移、復位"),
        "滚轮　中键拖　双击" => ("Scroll, middle drag, double-click", "滾輪　中鍵拖　按兩下"),
        "完成多边形" => ("Finish polygon", "完成多邊形"),
        "双击或回车" => ("Double-click or Enter", "按兩下或Enter"),
        "专注、退出" => ("Focus, exit", "專注、離開"),
        "退出会停止正在进行的分析或导出。" => ("Exiting will stop the current analysis or export.", "離開會停止正在進行的分析或匯出。"),
        "有未保存的操作。" => ("You have unsaved changes.", "有未儲存的操作。"),
        "返回" => ("Back", "返回"),
        "停止任务并退出" => ("Stop and exit", "停止工作並離開"),
        "不保存并退出" => ("Exit without saving", "不儲存並離開"),
        "正在核对原片" => ("Checking video", "正在核對原片"),
        "正在打开比赛" => ("Opening match", "正在開啟比賽"),
        "打开文件夹" => ("Open folder", "開啟資料夾"),
        "查看文件" => ("Show file", "檢視檔案"),

        // Drawing dock
        "静态" => ("Fixed", "靜態"),
        "在当前帧圈人、画线" => ("Draw rings and lines on this frame", "在目前影格圈人、畫線"),
        "动态" => ("Live", "動態"),
        "圈选球员，让脚环、连线或三角跟随移动" => ("Select players to track with rings, lines or a triangle", "圈選球員，讓腳環、連線或三角跟隨移動"),
        "选择" => ("Select", "選擇"),
        "选择与编辑　V" => ("Select and edit  V", "選擇與編輯　V"),
        "画圈" => ("Ring", "畫圈"),
        "选人" => ("Pick", "選人"),
        "圈人" => ("Ring", "圈人"),
        "画圈　C" => ("Draw a ring  C", "畫圈　C"),
        "选一人跟随，选多人动态连线　C" => ("Track one player or link several  C", "選一人跟隨，選多人動態連線　C"),
        "点选或拖圈，选多人静态连线　C" => ("Click or draw rings. Select several to link them  C", "點選或拖圈，選多人靜態連線　C"),
        "识别" => ("Detect", "辨識"),
        "球员" => ("Player", "球員"),
        "结束识别　P" => ("Stop detection  P", "結束辨識　P"),
        "识别球员，点框圈选　P" => ("Detect players and click boxes to select  P", "辨識球員，點框圈選　P"),
        "添加球员" => ("Add player", "新增球員"),
        "质量" => ("Quality", "品質"),
        "快速" => ("Fast", "快速"),
        "切换快速 Nano 与质量 Medium" => ("Switch between Fast (Nano) and Quality (Medium)", "切換快速 Nano 與品質 Medium"),
        "正在识别，点击取消" => ("Detecting. Click to cancel", "正在辨識，點選取消"),
        "场内" => ("Pitch", "場內"),
        "切换草坪内球员和全部人物" => ("Switch between on-pitch players and everyone", "切換草坪內球員和全部人物"),
        "上板" => ("Board", "上板"),
        "画线" => ("Line", "畫線"),
        "拖动画一条静态直线" => ("Drag to draw a fixed line", "拖曳繪製一條靜態直線"),
        "更多画笔与颜色" => ("More tools and colors", "更多畫筆與顏色"),
        "切换颜色，右键选择" => ("Cycle colors. Right-click to choose", "切換顏色，右鍵選擇"),
        "显示图示" => ("Show drawings", "顯示圖示"),
        "隐藏图示" => ("Hide drawings", "隱藏圖示"),
        "清除当前画面绘图，可撤销" => ("Clear drawings on this frame. You can undo this", "清除目前畫面繪圖，可復原"),

        // Tracking controls
        "跟随已中断" => ("Tracking interrupted", "跟隨已中斷"),
        "跟随中断，请重新选人" => ("Tracking interrupted. Select players again", "跟隨中斷，請重新選人"),
        "球员被挡住或已出画，请重新选人" => ("Player hidden or off screen. Select again", "球員被擋住或已出畫，請重新選人"),
        "跟随提前中断" => ("Tracking ended early", "跟隨提前中斷"),
        "已跟随" => ("Tracked", "已跟隨"),
        "切换跟随图层" => ("Switch tracking layer", "切換跟隨圖層"),
        "光柱" => ("Beam", "光柱"),
        "圆环" => ("Ring", "圓環"),
        "切换圆环与光柱" => ("Switch between ring and spotlight", "切換圓環與光柱"),
        "回放" => ("Replay", "回放"),
        "移除" => ("Remove", "移除"),
        "移除当前跟随，可撤销" => ("Remove this track. You can undo this", "移除目前跟隨，可復原"),
        "自动" => ("Auto", "自動"),
        "秒" => ("s", "秒"),
        "选段" => ("Clip", "選段"),
        "未能连续跟随，原标记已保留" => ("Could not track continuously. Original marks kept", "未能連續跟隨，原標記已保留"),
        "切镜停止" => ("Camera cut", "切換鏡頭即停止"),
        "跟随中断" => ("Track lost", "跟隨中斷"),
        "已停止" => ("Stopped", "已停止"),

        // Session
        "MatchFrame · 足球复盘" => ("MatchFrame · Football review", "MatchFrame · 足球複盤"),

        // Navigation and playback
        "打开录像或工程　Ctrl O" => ("Open video or project  Ctrl O", "開啟影片或專案　Ctrl O"),
        "复盘台" => ("Review", "複盤台"),
        "战术板" => ("Board", "戰術板"),
        "讲评" => ("Playlist", "講評"),
        "待关联" => ("Unlinked", "待連結"),
        "保存中" => ("Saving", "儲存中"),
        "已保存" => ("Saved", "已儲存"),
        "快捷键　F1" => ("Shortcuts  F1", "快速鍵　F1"),
        "比赛设置" => ("Match settings", "比賽設定"),
        "　导出" => ("  Export", "　匯出"),
        "打开比赛录像" => ("Open match video", "開啟比賽影片"),
        "拖入录像或工程" => ("Drop a video or project here", "拖入影片或專案"),
        "示例比赛" => ("Demo match", "範例比賽"),
        "定格投影" => ("Projected still", "定格投影"),
        "站位示意" => ("Positions", "站位示意"),
        "初始站位" => ("Start positions", "初始站位"),
        "跑位方案" => ("Runs", "跑位方案"),
        "停止" => ("Stop", "停止"),
        "　推演" => ("  Play", "　推演"),
        "推演跑位　空格" => ("Play runs  Space", "推演跑位　空白鍵"),
        "复位" => ("Reset", "復位"),
        "还原初始站位，可撤销" => ("Restore starting positions. You can undo this", "還原初始站位，可復原"),
        "撤销　Ctrl Z" => ("Undo  Ctrl Z", "復原　Ctrl Z"),
        "重做　Ctrl Y" => ("Redo  Ctrl Y", "重做　Ctrl Y"),
        "专注　F" => ("Focus  F", "專注　F"),
        "上一段　←" => ("Previous clip  ←", "上一段　←"),
        "后退五秒　←" => ("Back 5 seconds  ←", "後退五秒　←"),
        "上一帧　，" => ("Previous frame  ,", "上一影格　，"),
        "下一帧　。" => ("Next frame  .", "下一影格　。"),
        "下一段　→" => ("Next clip  →", "下一段　→"),
        "前进五秒　→" => ("Forward 5 seconds  →", "前進五秒　→"),
        "播放／暂停　空格" => ("Play / pause  Space", "播放／暫停　空白鍵"),
        "静音" => ("Mute", "靜音"),
        "　定格" => ("  Freeze", "　定格"),
        "保存定格　M" => ("Save still  M", "儲存定格　M"),
        "I　起点" => ("I  In", "I　起點"),
        "O　终点" => ("O  Out", "O　終點"),
        "将当前画面设为片段开头" => ("Set this frame as the clip start", "將目前畫面設為片段開頭"),
        "将当前画面设为片段结尾" => ("Set this frame as the clip end", "將目前畫面設為片段結尾"),
        "存片段" => ("Save clip", "存片段"),
        "重选" => ("Reset", "重選"),
        "全场" => ("Match", "全場"),
        "片段" => ("Clips", "片段"),
        "标记其他事件" => ("Tag another event", "標記事件"),
        "重新校准" => ("Recalibrate", "重新校準"),
        "四点校准" => ("Calibrate", "四點校準"),
        "请先打开录像并停在目标帧" => ("Open a video and pause on the target frame first", "請先開啟影片並停在目標影格"),
        "＋ 蓝队" => ("+ Blue", "＋ 藍隊"),
        "＋ 红队" => ("+ Red", "＋ 紅隊"),
        "＋ 球" => ("+ Ball", "＋ 球"),
        "摆放阵型" => ("Formation", "擺放陣型"),
        "讲评顺序" => ("Playlist order", "講評順序"),
        "比赛片段" => ("Clips", "比賽片段"),
        "搜索　Ctrl F" => ("Search  Ctrl F", "搜尋　Ctrl F"),
        "按动作筛选" => ("Filter by action", "按動作篩選"),
        "全部动作" => ("All actions", "全部動作"),
        "定格" => ("Still", "定格"),
        "动作、球队、号码或备注" => ("Action, team, number or note", "動作、球隊、號碼或備註"),
        "批量加入" => ("Add all", "批次加入"),
        "删除所选" => ("Delete", "刪除所選"),
        "点击片段旁的书签加入讲评" => ("Bookmark a clip to add it to the playlist", "點選片段旁的書籤加入講評"),
        "尚未标记片段" => ("No clips yet", "尚未標記片段"),
        "没有匹配的片段" => ("No matching clips", "沒有符合的片段"),
        "点击回看，拖动排序" => ("Click to replay, drag to reorder", "點選回看，拖曳排序"),
        "点击回看，再次点击编辑　·　Ctrl 多选" => ("Click to replay, click again to edit  ·  Ctrl for multi-select", "點選回看，再次點選編輯　·　Ctrl 多選"),
        "待确认 · " => ("Pending · ", "待確認 · "),
        "比分变化" => ("Score change", "比分變化"),
        "画面识别" => ("Visual detection", "畫面辨識"),
        "前移" => ("Move up", "前移"),
        "后移" => ("Move down", "後移"),
        "移出讲评" => ("Remove from playlist", "移出講評"),
        "加入讲评" => ("Add to playlist", "加入講評"),
        "开始讲评" => ("Play playlist", "開始講評"),
        "导出战术图" => ("Export board", "匯出戰術圖"),

        // On-pitch tools
        "已选 8 人，按 Esc 结束选取后可另起一组" => ("8 players selected. Press Esc to start another group", "已選 8 人，按 Esc 結束選取後可另起一組"),
        "请在空白战术板摆阵，避免替换已有站位" => ("Use a blank board to keep the existing positions", "請在空白戰術板擺陣，避免替換已有站位"),
        "原片未关联" => ("Video unlinked", "原片未連結"),
        "读取录像…" => ("Loading video…", "讀取影片…"),
        "队色与号码" => ("Team and number", "隊色與號碼"),
        "复制球员" => ("Duplicate player", "複製球員"),
        "减小线宽" => ("Thinner line", "減小線寬"),
        "增加线宽" => ("Thicker line", "增加線寬"),
        "调整透明度" => ("Adjust opacity", "調整透明度"),
        "调整张角" => ("Adjust angle", "調整張角"),
        "删除" => ("Delete", "刪除"),
        "核对四组地面交点" => ("Check the four pairs of pitch markings", "核對四組地面交點"),
        "点球场图上的对应位置" => ("Click the matching point on the pitch map", "點球場圖上的對應位置"),
        "点录像中的地面交点" => ("Click an intersection of pitch lines in the video", "點影片中的地面交點"),
        "上一步" => ("Back", "上一步"),
        "应用校准" => ("Apply", "應用校準"),

        // Support
        "支持作者" => ("Support the author", "支持作者"),
        "二维码不可用" => ("Code unavailable", "無法顯示 QR 碼"),
        "支付宝" => ("Alipay", "支付寶"),
        "微信支付" => ("WeChat Pay", "微信支付"),
        "开源不易，支持作者" => ("Help keep MatchFrame open source", "開源不易，支持作者"),

        // Video
        "比赛录像" => ("Match video", "比賽影片"),

        // System tray
        "显示复盘台" => ("Show review", "顯示複盤台"),
        "打开录像或工程…" => ("Open video or project…", "開啟影片或專案…"),
        "设置…" => ("Settings…", "設定…"),
        "最小化到托盘" => ("Minimize to tray", "最小化到系統匣"),
        "退出 MatchFrame" => ("Quit MatchFrame", "離開 MatchFrame"),

        // Project and export status
        "比赛练习" => ("Practice match", "比賽練習"),
        "已取消" => ("Canceled", "已取消"),
        "请等待导出完成或取消" => ("Wait for export to finish or cancel it", "請等候匯出完成或取消"),
        "录像缺失或内容已改变，可从文件菜单重新关联" => ("Video missing or changed. Relink it from Files", "影片缺失或內容已改變，可從檔案選單重新連結"),
        "与原片内容不同，未替换" => ("Video differs from the original. Kept the current file", "與原片內容不同，未替換"),
        "工程已关闭" => ("Project closed", "專案已關閉"),
        "跟随完成后自动播放" => ("Play after tracking", "跟隨完成後自動播放"),
        "跟随完成后保持暂停" => ("Pause after tracking", "跟隨完成後保持暫停"),
        "独立战术板可从文件菜单打开录像" => ("Open a video from Files on the tactics board", "獨立戰術板可從檔案選單開啟影片"),
        "请先收藏讲评片段" => ("Bookmark clips for the playlist first", "請先收藏講評片段"),
        "选择保存分类片段的文件夹" => ("Choose a folder for the clips", "選擇儲存分類片段的資料夾"),
        "标注图" => ("Annotated frame", "標註圖"),
        "事件表" => ("Events", "事件表"),
        "工程备份" => ("Project backup", "專案備份"),
        "原片" => ("Original", "原片"),
        "请先选择比赛片段" => ("Select match clips first", "請先選擇比賽片段"),
        "请先重新关联录像" => ("Relink the video first", "請先重新連結影片"),
        "分类切片" => ("Clips by type", "分類切片"),
        "文件已存在，请选择新名称" => ("File already exists. Choose another name", "檔案已存在，請選擇新名稱"),
        "请等待画面加载" => ("Wait for the frame to load", "請等待畫面載入"),
        "未找到原画面" => ("Original frame unavailable", "未找到原畫面"),
        "请先选择片段或设定范围" => ("Select a clip or set a range first", "請先選擇片段或設定範圍"),
        "导出讲评" => ("Export review", "匯出講評"),
        "导出原片" => ("Export original", "匯出原片"),
        "请先等待导出完成" => ("Wait for export to finish", "請先等待匯出完成"),
        "已关联原片" => ("Video linked", "已連結原片"),
        "导出意外中断" => ("Export interrupted", "匯出意外中斷"),
        "没有检测到人物，可以手动点选脚下" => ("No players detected. Click at a player's feet to select", "未偵測到人物，可手動點選腳下位置"),
        "匹配后保持暂停" => ("Pause after matching", "配對後保持暫停"),
        "匹配后播放" => ("Play after matching", "配對後播放"),

        // Drawing tools and project validation
        "移动与编辑　V" => ("Move and edit  V", "移動與編輯　V"),
        "传球　A" => ("Pass  A", "傳球　A"),
        "跑位　D" => ("Run  D", "跑位　D"),
        "圈选　C" => ("Select  C", "圈選　C"),
        "强调区域　R" => ("Highlight zone  R", "強調區域　R"),
        "视野　S" => ("Field of view  S", "視野　S"),
        "文字　T" => ("Text  T", "文字　T"),
        "擦除　E" => ("Erase  E", "擦除　E"),
        "矩形" => ("Rectangle", "矩形"),
        "球员脚点" => ("Player feet", "球員腳點"),
        "多边形" => ("Polygon", "多邊形"),
        "带球" => ("Dribble", "帶球"),
        "长传" => ("Long pass", "長傳"),
        "聚光" => ("Spotlight", "聚光"),
        "球员光环" => ("Player ring", "球員光環"),
        "至少保留两帧" => ("Keep at least two frames", "至少保留兩影格"),
        "锁定" => ("Lock", "鎖定"),
        "没有足够的连续跟随帧" => ("Not enough consecutive frames to track", "沒有足夠的連續跟隨影格"),
        "跟随框尺寸无效" => ("Invalid tracking box size", "跟隨框尺寸無效"),
        "跟随对象数不正确" => ("Invalid player count", "跟隨物件數不正確"),
        "跟随对象不完整" => ("Missing tracking target", "跟隨物件不完整"),
        "跟随轨迹无效" => ("Invalid track", "跟隨軌跡無效"),
        "主队" => ("Home", "主隊"),
        "客队" => ("Away", "客隊"),
        "战术定格" => ("Tactical still", "戰術定格"),
        "自选片段" => ("Custom clip", "自選片段"),
        "无法编辑此运动工程或版本过新，原文件未修改" => ("Unsupported sport or project version. Original file unchanged", "不支援這個運動項目或專案版本過新，原始檔案未修改"),
        "无效的工程配置" => ("Invalid project settings", "無效的專案設定"),
        "事件时段或编号异常" => ("Invalid event time or ID", "事件時段或編號異常"),
        "讲评清单引用失效" => ("Missing clip in playlist", "講評清單引用失效"),
        "图示数据无效" => ("Invalid drawing data", "圖示資料無效"),

        // Sports and action types
        "足球" => ("Football", "足球"),
        "传球" => ("Pass", "傳球"),
        "抢断" => ("Tackle", "攔截"),
        "定位球" => ("Set piece", "定位球"),
        "攻防转换" => ("Transition", "攻防轉換"),
        "压迫" => ("Press", "壓迫"),
        "防守" => ("Defense", "防守"),
        "进球" => ("Goal", "進球"),
        "羽毛球" => ("Badminton", "羽球"),
        "回合" => ("Rally", "回合"),
        "发球" => ("Serve", "發球"),
        "击球" => ("Stroke", "擊球"),
        "失误" => ("Error", "失誤"),
        "得分" => ("Point", "得分"),

        // Analysis and clips
        "无法读取比赛录像" => ("Cannot read match video", "無法讀取比賽影片"),
        "分析期间录像改变，请重新打开" => ("Video changed during analysis. Reopen it", "分析期間影片改變，請重新開啟"),
        "全场分析" => ("Scan match", "全場分析"),
        "在本机查找进球和射门，保留已有片段" => ("Find goals and shots locally. Existing clips are kept", "在本機尋找進球和射門，保留已有片段"),
        "正在取消" => ("Canceling", "正在取消"),
        "暂停" => ("Paused", "暫停"),
        "分析" => ("Scan", "分析"),
        "继续全场分析" => ("Resume match scan", "繼續全場分析"),
        "暂停全场分析" => ("Pause match scan", "暫停全場分析"),
        "取消全场分析" => ("Cancel match scan", "取消全場分析"),
        "显示全部动作" => ("Show all actions", "顯示全部動作"),
        "按此分类查看" => ("Filter by this category", "按此分類檢視"),
        "确认进球" => ("Confirm goal", "確認進球"),
        "确认射门" => ("Confirm shot", "確認射門"),
        "从片段起点播放，结束后返回关键时刻" => ("Play from the clip start and return to the key moment", "從片段起點播放，結束後返回關鍵時刻"),
        "确认并查看下一个候选。再次点片段可修改分类和时间" => ("Confirm and review the next clip. Click again to edit type and timing", "確認並檢視下一個候選。再次點片段可修改分類和時間"),
        "误报" => ("Dismiss", "誤報"),
        "移除此候选，Ctrl Z 可撤销" => ("Dismiss candidate. Ctrl Z to undo", "移除此候選，Ctrl Z 可復原"),
        "已移除候选　Ctrl Z 可撤销" => ("Dismissed  Ctrl Z to undo", "已移除候選　Ctrl Z 可復原"),
        "全场分析意外中断" => ("Scan interrupted", "全場分析意外中斷"),
        "已取消全场分析" => ("Scan canceled", "已取消全場分析"),

        // Match scan and classification
        "分析已取消" => ("Analysis canceled", "分析已取消"),
        "其他" => ("Other", "其他"),
        "请先选择片段" => ("Select a clip first", "請先選擇片段"),
        "片段时间有误" => ("Invalid clip time", "片段時間有誤"),
        "导出已取消" => ("Export canceled", "匯出已取消"),
        "已确认" => ("Confirmed", "已確認"),
        "手动" => ("Manual", "手動"),
        "比赛切片" => ("Match clips", "比賽切片"),

        // Preferences
        "常规" => ("General", "一般"),
        "比赛" => ("Match", "比賽"),
        "离线" => ("Offline", "離線"),
        "界面语言" => ("Language", "介面語言"),
        "简体中文" => ("简体中文", "简体中文"),
        "繁體中文" => ("繁體中文", "繁體中文"),
        "球员识别" => ("Players", "球員辨識"),
        "动作" => ("Action", "動作"),
        "前留（秒）" => ("Before (s)", "前留（秒）"),
        "后留（秒）" => ("After (s)", "後留（秒）"),

        // Supplemental labels and status messages
        "暂无最近工程" => ("No recent projects", "沒有最近的專案"),
        "识别模型等级" => ("Detection model tier", "辨識模型等級"),
        "精细识别" => ("Accurate", "精細辨識"),
        "快速识别" => ("Fast", "快速辨識"),
        "球员识别模型" => ("Player detection model", "球員辨識模型"),
        "高精度 · Medium" => ("Accurate · Medium", "高精度 · Medium"),
        "球员筛选" => ("Player filter", "球員篩選"),
        "优先草坪内" => ("Prefer players on grass", "優先草地上的球員"),
        "高精度" => ("Accurate", "高精度"),
        "战术图" => ("Tactics", "戰術圖"),
        "选择片段" => ("Select clips", "選擇片段"),
        "空格回放" => ("Space to replay", "空白鍵重播"),
        "保存当前工程失败" => ("Could not save the project", "無法儲存目前專案"),
        "定格图保存失败" => ("Could not save still", "無法儲存定格圖"),
        "保存失败" => ("Save failed", "儲存失敗"),
        "未保存" => ("Unsaved", "尚未儲存"),
        "缩略图未保存" => ("Thumbnail not saved", "縮圖未儲存"),
        "全场分析完成" => ("Scan complete", "全場分析完成"),
        "未找到进球或射门候选" => ("No possible goals or shots found", "找不到可能的進球或射門"),
        "没有新增候选" => ("No new candidates", "沒有新增候選"),
        "播放讲评" => ("Play playlist", "播放講評"),
        "图形界面未能启动" => ("Could not start MatchFrame", "無法啟動圖形介面"),
        "已标记" => ("Tagged", "已標記"),
        "关闭" => ("Close", "關閉"),
        "请先选段" => ("Select a clip first", "請先選段"),
        "全场分析失败" => ("Scan failed", "全場分析失敗"),
        "跟随时长" => ("Duration", "跟隨時間"),
        "球员识别模型 · 快速 Nano / 高精度 Medium" => ("Player detection model · Fast Nano / Accurate Medium", "球員辨識模型 · 快速 Nano / 高精度 Medium"),
        "识别模型" => ("Model", "辨識模型"),
        "跟随中" => ("Tracking", "跟隨中"),
        "正在计算" => ("Processing", "正在計算"),
        "拖动两端调整跟随时长，向右延长会继续跟踪" => ("Drag either end to adjust duration. Extend right to keep tracking", "拖曳兩端調整跟隨時間，向右延長可繼續追蹤"),
        "，　。" => (",    .", "，　。"),

        // Drawing status
        "图像尺寸异常" => ("Invalid image size", "影像尺寸異常"),
        "系统字体无法加载" => ("Could not load system font", "系統字型無法載入"),
        "跑位推演" => ("Play runs", "跑位推演"),

        // Pitch calibration
        "请标出四对地面交点" => ("Mark four pairs of pitch line intersections", "請標出四對地面交點"),
        "点位重复或共线，请重新选点" => ("Points overlap or align. Choose other points", "點位重複或共線，請重新選點"),
        "点位对应不一致，检查顺序" => ("Check the order of the matching points", "點位對應不一致，檢查順序"),
        "投影退化，请使用分散的交点" => ("Use intersections farther apart for calibration", "投影退化，請使用分散的交點"),

        // Media and export diagnostics
        "原片未找到" => ("Original video not found", "原片未找到"),
        "系统不支持此录像，请选择 H.264 MP4" => ("Unsupported video. Choose an H.264 MP4", "系統不支援此影片，請選擇 H.264 MP4"),
        "视频或音频解码组件不可用" => ("Video or audio decoder unavailable", "影片或音訊解碼元件不可用"),
        "解码中断" => ("Decoding interrupted", "解碼中斷"),
        "不支持的音轨格式" => ("Unsupported audio track", "不支援的音軌格式"),
        "分析前请先将旋转录像转正" => ("Rotate video upright before analysis", "分析前請先將旋轉影片轉正"),
        "暂不支持此录像的尺寸或行宽" => ("Unsupported video size or row stride", "暫不支援此影片的尺寸或行寬"),
        "不完整的视频帧" => ("Incomplete video frame", "不完整的影格"),
        "录像解码提前结束，未写入不完整的结果" => ("Video ended early. Incomplete results were discarded", "影片解碼提前結束，未寫入不完整的結果"),
        "跟踪时段无效" => ("Invalid tracking range", "追蹤時段無效"),
        "已取消跟踪" => ("Tracking canceled", "已取消追蹤"),
        "视频帧时刻不连续" => ("Discontinuous frame timestamps", "影格時刻不連續"),
        "视频帧尺寸变化" => ("Frame size changed", "影格尺寸變化"),
        "录像时长无效" => ("Invalid video duration", "影片長度無效"),
        "不支持的画面尺寸" => ("Unsupported frame size", "不支援的畫面尺寸"),
        "解码帧不完整" => ("Incomplete decoded frame", "解碼影格不完整"),
        "录像中没有视频帧" => ("No video frames found", "影片中沒有影格"),
        "定位失败" => ("Seek failed", "定位失敗"),
        "音轨不可用" => ("Audio unavailable", "音軌不可用"),
        "未找到音频设备" => ("No audio device found", "未找到音訊裝置"),
        "媒体样本太大" => ("Media sample too large", "媒體樣本太大"),
        "媒体样本行宽无效" => ("Invalid media sample row stride", "媒體樣本行寬無效"),
        "旋转录像暂不支持带标注导出，请先将原片转正" => ("Rotate video upright before exporting drawings", "旋轉影片暫不支援帶標註匯出，請先將原片轉正"),
        "带标注导出需要与工程匹配且宽高为偶数的录像" => ("Drawings require matching video with even width and height", "帶標註匯出需要與專案相符且寬高為偶數的影片"),
        "不支持此录像的解码行宽" => ("Unsupported video row stride", "不支援此影片的解碼行寬"),
        "系统 H.264 编码器不支持该尺寸" => ("System H.264 encoder does not support this size", "系統 H.264 編碼器不支援該尺寸"),
        "仅支持 44.1 或 48 kHz 单声道与立体声导出" => ("Export supports mono or stereo at 44.1 or 48 kHz only", "僅支援 44.1 或 48 kHz 單聲道與立體聲匯出"),
        "标注改变了画面尺寸" => ("Drawing changed the frame size", "標註改變了畫面尺寸"),
        "定格位置没有可用画面" => ("No frame at the selected freeze point", "定格位置沒有可用畫面"),
        "选择范围内没有视频帧" => ("No frames in this range", "選擇範圍內沒有影格"),
        "定格位置须在片段内、按时间递增，时长须大于零" => ("Stills must be in order inside the clip and last longer than zero", "定格位置須在片段內、按時間遞增，時長須大於零"),
        "片段范围不正确" => ("Invalid clip range", "片段範圍不正確"),
        "请改用新文件名，不覆盖已有文件" => ("Choose a new name to keep the existing file", "請改用新檔案名，不覆蓋已有檔案"),
        "定格总时长超出可用范围" => ("Total freeze time exceeds the limit", "定格總時長超出可用範圍"),
        "无效路径" => ("Invalid path", "無效路徑"),
        "生成文件无法重开" => ("Could not reopen exported file", "生成檔案無法重開"),
        "导出音轨检查失败" => ("Exported audio check failed", "匯出音軌檢查失敗"),
        "导出时长异常" => ("Unexpected export duration", "匯出時長異常"),

        // Match analysis diagnostics
        "缺少比赛分析模型" => ("Match analysis model missing", "缺少比賽分析模型"),
        "比赛分析模型校验失败" => ("Match analysis model verification failed", "比賽分析模型驗證失敗"),
        "缺少图像特征" => ("Image features missing", "缺少影像特徵"),
        "图像特征形状不符" => ("Unexpected image feature dimensions", "影像特徵形狀不符"),
        "缺少事件输出" => ("Missing event output", "缺少事件輸出"),
        "缺少时间偏移" => ("Missing time offset", "缺少時間偏移"),
        "事件输出形状不符" => ("Unexpected event output dimensions", "事件輸出形狀不符"),
        "模型分数无效" => ("Invalid model score", "模型分數無效"),
        "缺少推理组件" => ("Inference runtime missing", "缺少推理元件"),
        "分析已停止" => ("Analysis stopped", "分析已停止"),
        "视频解码任务中断" => ("Video decoding interrupted", "影片解碼工作中斷"),
        "解码结果或特征数量不符" => ("Frame and feature counts differ", "解碼結果或特徵數量不符"),

        // Inference diagnostics
        "分析帧数有误" => ("Invalid frame count", "分析影格數有誤"),
        "模型缺少事件输出" => ("Model missing event output", "模型缺少事件輸出"),
        "模型的输出维度有误" => ("Unexpected model output dimensions", "模型的輸出維度有誤"),
        "模型分数异常" => ("Unexpected model score", "模型分數異常"),
        "请先打开比赛录像" => ("Open a match video first", "請先開啟比賽影片"),
        "缺少比赛分析模型，请重新安装完整版本" => ("Match analysis model missing. Reinstall the full application", "缺少比賽分析模型，請重新安裝完整版本"),
        "没有可分析的画面" => ("No frames to analyze", "沒有可分析的畫面"),

        // Project files
        "无输出目录" => ("No output folder", "無輸出目錄"),
        "此工程已在另一个窗口编辑" => ("Project open in another window", "此專案已在另一個視窗編輯"),
        "工程不存在" => ("Project not found", "專案不存在"),
        "无法读取工程" => ("Could not read project", "無法讀取專案"),
        "目标文件已存在，请选择新名称" => ("File exists. Choose a different name", "目標檔案已存在，請選擇新名稱"),
        "目标路径错误" => ("Invalid destination path", "目標路徑錯誤"),
        "备份校验失败" => ("Backup verification failed", "備份驗證失敗"),

        // Tracking diagnostics
        "请选取清晰完整的球员" => ("Select a clearly visible player", "請選取清晰完整的球員"),
        "球员靠近边界或缺少可跟踪的特征" => ("Too close to the edge or too few features to track", "球員靠近邊界或缺少可追蹤的特徵"),
        "请选择没有重叠的球员" => ("Select players who do not overlap", "請選擇沒有重疊的球員"),
        "请选择一至八名球员" => ("Select 1 to 8 players", "請選擇一至八名球員"),
        "请从实际视频帧开始跟踪" => ("Start tracking on a video frame", "請從實際影格開始追蹤"),

        // Player detection diagnostics
        "未知识别模型" => ("Unknown detection model", "未知辨識模型"),
        "未安装识别包，仍可手动圈选" => ("Detection pack missing. You can still draw rings", "未安裝辨識包，仍可手動圈選"),
        "模型校验失败，请重新安装识别包" => ("Model verification failed. Reinstall the detection pack", "模型驗證失敗，請重新安裝辨識包"),
        "模型缺少检测框" => ("Model missing detection boxes", "模型缺少偵測框"),
        "模型缺少类别" => ("Model missing classes", "模型缺少類別"),
        "空白画面无法识别" => ("Cannot detect players on a blank frame", "空白畫面無法辨識"),
        "质量模型不可用，可切换快速" => ("Accurate model unavailable. Switch to Fast", "高精度模型不可用，可切換快速"),
        "快速模型不可用，可切换质量" => ("Fast model unavailable. Switch to Accurate", "快速模型不可用，可切換高精度"),
        "识别运行库异常，仍可手工画图" => ("Detection runtime unavailable. You can still draw", "辨識執行階段異常，仍可手工畫圖"),
        _ => return s,
    };
    if lang == Language::En {
        english
    } else {
        traditional
    }
}

/// Only match formats generated by the UI. Keep filenames and unrecognized
/// labels intact. Never store the result in an event or project.
pub(super) fn localize(s: &str) -> Cow<'_, str> {
    if cfg!(target_os = "macos") && s.contains("Ctrl") {
        return Cow::Owned(tr(s).replace("Ctrl Y", "⇧ ⌘ Z").replace("Ctrl", "⌘"));
    }
    if language() == Language::Zh || s.is_ascii() {
        return Cow::Borrowed(s);
    }
    let label = tr(s);
    if label != s {
        return Cow::Borrowed(label);
    }
    dynamic(s).map_or(Cow::Borrowed(s), Cow::Owned)
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn timestamp(s: &str) -> bool {
    s.contains(':') && s.split(':').all(digits)
}

fn elapsed(s: &str) -> Option<String> {
    if timestamp(s) {
        return Some(s.to_owned());
    }
    let n = s.strip_suffix(" 秒")?;
    if !digits(n)
        && !n
            .split_once('.')
            .is_some_and(|(a, b)| digits(a) && digits(b))
    {
        return None;
    }
    Some(format!("{n} {}", tr("秒")))
}

fn counted(n: &str, one: &str, many: &str, tw: &str) -> String {
    let noun = match language() {
        Language::Tw => tw,
        _ if n == "1" => one,
        _ => many,
    };
    format!("{n} {noun}")
}

fn dynamic(s: &str) -> Option<String> {
    let en = language() == Language::En;
    if let Some((key, n)) = s.split_once(' ') {
        let n = n.trim_start();
        match (key, n) {
            ("比赛片段" | "讲评顺序" | "进球" | "射门" | "待确认", n) if digits(n) =>
            {
                return Some(format!("{}  {n}", tr(key)));
            }
            ("分析" | "暂停", n) if n.strip_suffix('%').is_some_and(digits) => {
                return Some(format!("{} {n}", tr(key)));
            }
            ("比分变化" | "画面识别", "· 待确认") => {
                return Some(format!("{} · {}", tr(key), tr("待确认")));
            }
            ("待确认", "· 进球" | "· 射门") => {
                return Some(format!("{} · {}", tr(key), tr(n.strip_prefix("· ")?)));
            }
            (n, "个对象") if digits(n) => {
                return Some(counted(n, "object", "objects", "個物件"))
            }
            (n, "段") if digits(n) => return Some(counted(n, "clip", "clips", "段")),
            _ => {}
        }
    }
    if let Some(n) = s
        .strip_prefix("将 ")
        .and_then(|v| v.strip_suffix(" 人放入战术板"))
        .filter(|v| digits(v))
    {
        return Some(if en {
            format!("Add {} to the board", counted(n, "player", "players", "人"))
        } else {
            format!("將 {n} 人放到戰術板")
        });
    }
    if let Some(n) = s
        .strip_prefix("已投影 ")
        .and_then(|v| v.strip_suffix(" 个场内脚点"))
        .filter(|v| digits(v))
    {
        return Some(if en {
            format!(
                "Projected {} onto the pitch",
                counted(n, "player", "players", "人")
            )
        } else {
            format!("已投影 {n} 個場內腳點")
        });
    }
    if let Some((i, problem)) = s.strip_prefix("第 ").and_then(|v| v.split_once(" 圈")) {
        if digits(i)
            && matches!(
                problem,
                "没找到球员，请把圈移到球员身上"
                    | "有两名球员，请把圈移近要跟随的人"
                    | "与另一圈选中了同一人，请调整后重试"
            )
        {
            return Some(if en {
                format!("Ring {i}  {}", tr(problem))
            } else {
                format!("第 {i} 圈{}", tr(problem))
            });
        }
    }
    if let Some((i, task)) = s.strip_prefix("第 ").and_then(|v| v.split_once(" 对　")) {
        if digits(i) && matches!(task, "点球场图上的对应位置" | "点录像中的地面交点")
        {
            return Some(if en {
                format!("Pair {i}  {}", tr(task))
            } else {
                format!("第 {i} 對　{}", tr(task))
            });
        }
    }
    if let Some(kind) = s
        .strip_prefix("回放")
        .and_then(|v| v.strip_suffix("，按 V 可拖动脚点"))
    {
        if matches!(kind, "连线" | "锁定" | "三角") {
            return Some(if en {
                format!(
                    "Replay {}. Press V to adjust foot positions",
                    tr(kind).to_ascii_lowercase()
                )
            } else {
                format!("重播{}，按 V 可拖曳腳點", tr(kind))
            });
        }
    }
    if let Some((r, h)) = s
        .strip_suffix(" 次击球")
        .and_then(|v| v.split_once(" 个回合　"))
    {
        if digits(r) && digits(h) {
            return Some(format!(
                "{}  {}",
                counted(r, "rally", "rallies", "個回合"),
                counted(h, "stroke", "strokes", "次擊球")
            ));
        }
    }
    if let Some((ratio, tail)) = s.split_once("  成功 ") {
        let (ok, total) = ratio.split_once('／')?;
        let (rate, pending) = tail.split_once("%　待定 ")?;
        if [ok, total, rate, pending].into_iter().all(digits) {
            return Some(format!(
                "{ok}/{total}  {} {rate}%  {} {pending}",
                tr("成功"),
                tr("待定")
            ));
        }
    }
    if let Some((clock, title)) = s
        .split_once("　已标记")
        .filter(|(clock, _)| timestamp(clock))
    {
        return Some(format!("{clock}  {} {}", tr("已标记"), tr(title)));
    }
    if let Some(label) = export_label(s) {
        return Some(label);
    }
    if let Some((label, rest)) = s.split_once('　') {
        match label {
            "全场分析完成" => {
                let (duration, result) = rest.split_once('　')?;
                if matches!(result, "未找到进球或射门候选" | "没有新增候选") {
                    return Some(format!(
                        "{}  {}  {}",
                        tr(label),
                        elapsed(duration)?,
                        tr(result)
                    ));
                }
            }
            "新增待确认" => {
                let (goals, rest) = rest.strip_prefix("进球 ")?.split_once("　射门 ")?;
                let (shots, duration) = rest.split_once("　用时 ")?;
                if digits(goals) && digits(shots) {
                    let t = elapsed(duration)?;
                    return Some(if en {
                        format!(
                            "New for review  {}  {}  {t}",
                            counted(goals, "goal", "goals", ""),
                            counted(shots, "shot", "shots", "")
                        )
                    } else {
                        format!("新增待確認　進球 {goals}　射門 {shots}　用時 {t}")
                    });
                }
            }
            "播放讲评" if digits(rest) => return Some(format!("{}  {rest}", tr(label))),
            "已跟随" | "跟随提前中断" | "跟随中断" | "已停止" | "切镜停止" => {
                if let Some(t) = rest.strip_suffix("　空格回放") {
                    return Some(format!(
                        "{}  {}  {}",
                        tr(label),
                        elapsed(t)?,
                        tr("空格回放")
                    ));
                }
                return Some(format!("{}  {}", tr(label), elapsed(rest)?));
            }
            "已保存" => return Some(format!("{}  {rest}", tr(label))),
            "音轨不可用"
            | "未保存"
            | "保存失败"
            | "保存当前工程失败"
            | "缩略图未保存"
            | "定格图保存失败"
            | "图形界面未能启动" => {
                // Preserve external OS errors unless our own messages match exactly.
                return Some(format!("{}  {}", tr(label), tr(rest)));
            }
            _ => {}
        }
    }
    elapsed(s)
}

// The export dialog can translate its title before adding scope and duration.
fn export_label(s: &str) -> Option<String> {
    let (title, suffix) = s.rsplit_once('　')?;
    if let Some(base) = title.strip_suffix("　·") {
        if base == "分类切片 MP4" || base == tr("分类切片 MP4") {
            let (scope, count) = suffix.split_once(' ')?;
            if !matches!(scope, "全部" | "讲评清单" | "已选" | "当前筛选") {
                return None;
            }
            let (n, pending) = count.split_once(" 段")?;
            if !digits(n) {
                return None;
            }
            let mut label = format!(
                "{} · {} {}",
                tr("分类切片 MP4"),
                tr(scope),
                counted(n, "clip", "clips", "段")
            );
            if !pending.is_empty() {
                let p = pending.strip_prefix("（待确认 ")?.strip_suffix('）')?;
                if !digits(p) {
                    return None;
                }
                label.push_str(&format!(" ({} {p})", tr("待确认")));
            }
            return Some(label);
        }
    }
    for source in ["讲评 MP4　·　图示与跟随", "选段 MP4　·　原片，不含图示"] {
        if title == source || title == tr(source) {
            let info = if suffix == "请先选段" {
                tr(suffix).to_string()
            } else {
                elapsed(suffix)?
            };
            return Some(format!("{}  {info}", tr(source)));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_is_local_to_the_ui_thread() {
        set_language(Language::En);
        assert_eq!(tr("设置"), "Settings");
        let other = std::thread::spawn(|| {
            assert_eq!(language(), Language::Zh);
            assert_eq!(
                localize("新增待确认　进球 1　射门 2　用时 12.5 秒"),
                "新增待确认　进球 1　射门 2　用时 12.5 秒"
            );
            set_language(Language::Tw);
            assert_eq!(tr("设置"), "設定");
            assert_eq!(tr("球员识别模型"), "球員辨識模型");
            assert_eq!(tr("简体中文"), "简体中文");
        });
        other.join().unwrap();
        assert_eq!(tr("战术板"), "Board");
        assert_eq!(tr("繁體中文"), "繁體中文");
        set_language(Language::Zh);
    }

    #[test]
    fn labels_preserve_numbers_and_do_not_rewrite_user_text() {
        set_language(Language::En);
        assert_eq!(localize("分析 45%"), "Scan 45%");
        assert_eq!(localize("射门 13"), "Shot  13");
        assert_eq!(
            localize("新增待确认　进球 1　射门 2　用时 12.5 秒"),
            "New for review  1 goal  2 shots  12.5 s"
        );
        assert_eq!(
            localize("全场分析完成　01:35　没有新增候选"),
            "Scan complete  01:35  No new candidates"
        );
        assert_eq!(localize("已跟随　4.2 秒"), "Tracked  4.2 s");
        assert_eq!(localize("1 个回合　3 次击球"), "1 rally  3 strokes");
        assert_eq!(localize("将 3 人放入战术板"), "Add 3 players to the board");
        assert_eq!(
            localize("第 2 圈没找到球员，请把圈移到球员身上"),
            "Ring 2  No player found. Move the ring onto a player"
        );
        assert_eq!(localize("保存失败　无效路径"), "Save failed  Invalid path");
        assert_eq!(localize("待确认 · 进球"), "Pending · Goal");
        assert_eq!(localize("已保存　主队·射门.mp4"), "Saved  主队·射门.mp4");
        for note in [
            "进球前的一次传球",
            "2 秒后转身",
            "射门 3 号",
            "回放左路",
            "脚下传球.mp4",
            "Other notes",
        ] {
            assert!(matches!(localize(note), Cow::Borrowed(s) if s == note));
        }
        set_language(Language::Tw);
        assert_eq!(localize("3 个对象"), "3 個物件");
        assert_eq!(
            localize("新增待确认　进球 1　射门 2　用时 12.5 秒"),
            "新增待確認　進球 1　射門 2　用時 12.5 秒"
        );
        set_language(Language::Zh);
    }

    #[test]
    fn export_labels_accept_pretranslated_titles() {
        set_language(Language::En);
        for title in ["分类切片 MP4", tr("分类切片 MP4")] {
            let label = format!("{title}　·　已选 3 段（待确认 1）");
            assert_eq!(
                localize(&label),
                "Clips by type MP4 · Selected 3 clips (Pending 1)"
            );
        }
        let label = format!("{}　3.50 秒", tr("选段 MP4　·　原片，不含图示"));
        assert_eq!(
            localize(&label),
            "Clip MP4  ·  Original video, no drawings  3.50 s"
        );
        set_language(Language::Zh);
    }
}
