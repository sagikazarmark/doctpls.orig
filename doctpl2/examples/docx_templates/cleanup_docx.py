#!/usr/bin/env python3
"""
Post-process DOCX files to remove empty table rows left behind
by control flow tags ({% for %}, {% endfor %}, etc.)
"""

import sys
import zipfile
import re
import io
from pathlib import Path


def remove_empty_table_rows(xml_content: str) -> str:
    """Remove table rows that contain only empty or whitespace text."""

    # Match table rows (including multiline)
    row_pattern = re.compile(r'<w:tr\b[^>]*>.*?</w:tr>', re.DOTALL)

    # Pattern to extract text content from <w:t> elements
    text_pattern = re.compile(r'<w:t[^>]*>([^<]*)</w:t>')

    def check_row(match):
        row = match.group(0)

        # Find all text content in the row
        texts = text_pattern.findall(row)

        # Check if there's any non-whitespace content
        has_content = any(text.strip() for text in texts)

        if has_content:
            return row
        else:
            # Remove empty rows
            return ''

    return row_pattern.sub(check_row, xml_content)


def process_docx(input_path: str, output_path: str = None):
    """Process a DOCX file and remove empty table rows."""

    if output_path is None:
        output_path = input_path

    # Read the DOCX file
    with zipfile.ZipFile(input_path, 'r') as zin:
        # Create output in memory
        output_buffer = io.BytesIO()

        with zipfile.ZipFile(output_buffer, 'w', zipfile.ZIP_DEFLATED) as zout:
            for item in zin.namelist():
                content = zin.read(item)

                # Process XML content files
                if item.endswith('.xml') and 'word/' in item:
                    try:
                        xml_str = content.decode('utf-8')
                        cleaned = remove_empty_table_rows(xml_str)
                        content = cleaned.encode('utf-8')
                    except Exception as e:
                        print(f"Warning: Could not process {item}: {e}", file=sys.stderr)

                zout.writestr(item, content)

    # Write the output file
    with open(output_path, 'wb') as f:
        f.write(output_buffer.getvalue())

    print(f"Processed: {input_path} -> {output_path}")


def main():
    if len(sys.argv) < 2:
        print("Usage: cleanup_docx.py <input.docx> [output.docx]")
        print("       If output is not specified, input file is overwritten.")
        sys.exit(1)

    input_path = sys.argv[1]
    output_path = sys.argv[2] if len(sys.argv) > 2 else None

    process_docx(input_path, output_path)


if __name__ == '__main__':
    main()
