"""Build an offline comparison from reviewed Markdown and upstream source."""
import collections
import json
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

root = Path(__file__).resolve().parents[1]
up = root.parent / "v2rayN"
rows = []
seen = set()


def read(path):
    return path.read_text(encoding="utf-8-sig")


def add(section, view, title, state, rust, check):
    rows.append([section, view, title, state, rust, check])


def table(file):
    section = view = ""
    for line in read(root / file).splitlines():
        if line.startswith("## "):
            section = line[3:]
        if line.startswith("### "):
            view = line.split("[")[1].split(".")[0]
        if line.startswith("| ") and not line.startswith(("| 原版入口及結果 |", "| 原版畫面與設計 |", "| 原名與位置 |", "| 方法", "| 領域")):
            yield section, view, line[2:-2].split(" | ")


for section, view, cells in table("PARITY.md"):
    if not section:
        continue
    name, title, status, evidence = cells
    seen.add((view, name[1:].split("]")[0]))
    add("Windows", view + " · " + section, title + " " + name, status, evidence,
        "待核對焦點、按鍵範圍、執行結果" if "鍵" in section else "待比對入口層級、步驟、結果及重開狀態")

for filename, category in [("WORKFLOWS", "操作流程"), ("DESIGN", "介面設計"), ("SERVICES", "核心服務")]:
    for section, _, cells in table(filename + ".md"):
        a, b, c = cells
        if category != "核心服務":
            add(category, section, a, "阻斷替代" if "阻斷替代" in c else "待實測", b, c)
        elif c == "缺少":
            add("WebAPI", a, b, "缺少", "未提供相容管理端點", "需比對認證、回應與副作用")
        else:
            add(category, a, b, "待核對", c, "依原版輸入及輸出驗收")

labels = {}
for suffix in ["", ".zh-Hant"]:
    for item in ET.parse(up / f"ServiceLib/Resx/ResUI{suffix}.resx").findall("data"):
        labels[item.get("name")] = item.findtext("value") or ""


def local(key):
    return key.split("}")[-1].split(":")[-1]


controls = set("Button ToggleButton CheckBox RadioButton MenuItem TextBox PasswordBox ComboBox Slider NumericUpDown ToggleSwitch SplitButton DropDownButton Hyperlink DataGrid TabItem ListBox ListView TreeView DatePicker HotKeyBox".split())
for app, ext in [("Windows", "xaml"), ("Desktop", "axaml")]:
    for path in sorted((up / f"v2rayN.{app}/Views").glob("*." + ext)):
        for i, elem in enumerate(ET.parse(path).iter()):
            kind = local(elem.tag)
            if kind not in controls:
                continue
            attributes = {local(k): v for k, v in elem.attrib.items()}
            name = attributes.get("Name", "")
            title = next((attributes[k] for k in ["Header", "Content", "Text", "Command", "ToolTip", "IsChecked", "SelectedItem", "Watermark"] if k in attributes), "")
            if match := re.search(r"ResUI\.(\w+)", title):
                title = labels.get(match[1], match[1])
            same = name and (path.stem, name) in seen
            if app == "Windows" and same:
                continue
            link = f"[{name or kind + ' #' + str(i)}](../v2rayN/{path.relative_to(up).as_posix()})"
            add("Avalonia" if app == "Desktop" else "WPF 補查", path.stem + " · " + kind, title + " " + link,
                "待核對", "Windows 有同名項，見 Windows 表" if same else "尚未建立獨立操作對照",
                "核對可見條件與事件處理，未命名控制項可能與既有列重疊")

mapping = read(root / "src/desktop/options/import.rs").lower()
for file in sorted((up / "ServiceLib/Models/Configs").glob("*.cs")):
    group = file.stem
    for i, line in enumerate(read(file).splitlines(), 1):
        if m := re.search(r"public (?:partial )?class (\w+)", line):
            group = m[1]
        if m := re.search(r"public\s+(.+?)\s+(\w+)\s*\{\s*get\s*;", line):
            name = m[2]
            found = '"' + name.lower() + '"' in mapping
            add("配置欄位", group, f"[{name}](../v2rayN/ServiceLib/Models/Configs/{file.name}#L{i}) {m[1]}",
                "待核對", "匯入模組有同名字串" if found else "未在設定匯入模組找到同名字串",
                "需比對預設值、轉換和儲存結果，另查獨立模組與別名")

counts = collections.Counter(r[0] for r in rows)
print(dict(counts))
api = set()
for file in (up / "v2rayN.WebAPI/Api").glob("*.cs"):
    api.update((method.upper(), path) for method, path in re.findall(r'\.Map(Get|Post|Delete|Patch|Put)\("([^"]+)"', read(file)))
documented = {(r[1], r[2].split(chr(96))[1]) for r in rows if r[0] == "WebAPI"}
if api != documented:
    sys.exit("Review WebAPI changes: " + str(api ^ documented))
for view in (up / "v2rayN.Windows/Views").glob("*.xaml"):
    if view.name + ")" not in read(root / "DESIGN.md"):
        sys.exit("Review design: " + view.name)
output = root / "INVENTORY.html"
data = json.dumps(rows, ensure_ascii=False, indent=None, separators=(",", ":")).replace("<", "\\u003c").replace("],[\"", "],\n[\"")
html = read(root / "scripts/inventory.template").replace("__DATA__", data)
windows = collections.Counter(r[3] for r in rows if r[0] == "Windows")
html = html.replace("__CONNECTED__", str(windows["已接上"])).replace("__PARTIAL__", str(windows["部分"]))
if "--check" in sys.argv:
    if read(output) != html:
        sys.exit("Run python scripts/inventory.py and review the changes")
else:
    output.write_text(html, encoding="utf-8", newline="\n")
