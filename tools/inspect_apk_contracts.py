"""Extract selected DEX class fields, signatures and disassembly for API research.

Install the isolated reader with:
  py -m pip install --target .tools/apk-reader androguard==4.1.4
Example:
  py tools/inspect_apk_contracts.py --dex ../4/unpacked/com.soundcloud.android/classes6.dex --pattern '/activity/feed/api/ActivitiesQueriesKt;' --out .tools/activities.txt
"""
import argparse
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / ".tools/apk-reader"))
from androguard.core.dex import DEX
from loguru import logger

logger.remove()


def annotations(cm, offset):
    if not offset:
        return []
    result = []
    for reference in cm.get_annotation_set_item(offset).get_annotation_off_item():
        annotation = reference.get_annotation_item().get_annotation()
        name = cm.get_type(annotation.get_type_idx())
        if "Json" not in name and "SerializedName" not in name and "retrofit" not in name:
            continue
        values = {cm.get_string(element.get_name_idx()): element.get_value().get_value() for element in annotation.get_elements()}
        result.append(f"{name} {values!r}")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dex", action="append", required=True, type=Path)
    parser.add_argument("--pattern", action="append", required=True)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    patterns = [re.compile(pattern) for pattern in args.pattern]
    lines = []
    found = []
    for path in args.dex:
        dex = DEX(path.read_bytes())
        for cls in dex.get_classes():
            if not any(pattern.search(cls.get_name()) for pattern in patterns):
                continue
            found.append(f"{path.name}: {cls.get_name()}")
            lines.append(f"\nDEX {path.name} CLASS {cls.get_name()}")
            directory = cls.CM.get_annotations_directory_item(cls.get_annotations_off()) if cls.get_annotations_off() else None
            field_annotations = {item.get_field_idx(): annotations(cls.CM, item.get_annotations_off()) for item in directory.get_field_annotations()} if directory else {}
            method_annotations = {item.get_method_idx(): annotations(cls.CM, item.get_annotations_off()) for item in directory.get_method_annotations()} if directory else {}
            for field in cls.get_fields():
                lines.append(f"FIELD {field.get_name()} {field.get_descriptor()}")
                lines.extend(f"  ANNOTATION {annotation}" for annotation in field_annotations.get(field.get_field_idx(), []))
            for method in cls.get_methods():
                lines.append(f"\nMETHOD {method.get_name()} {method.get_descriptor()}")
                lines.extend(f"  ANNOTATION {annotation}" for annotation in method_annotations.get(method.get_method_idx(), []))
                lines.extend(f"  {instruction.get_name()} {instruction.get_output()}" for instruction in method.get_instructions())
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text("\n".join(lines), encoding="utf-8")
    print("\n".join(found))
    print(f"Wrote {len(lines)} lines to {args.out}")


if __name__ == "__main__":
    main()
