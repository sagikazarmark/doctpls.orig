#!/bin/bash
# Render a DOCX template and clean up empty rows
# Usage: render_template.sh <template.docx> <data.json> <output.docx>

if [ $# -lt 3 ]; then
    echo "Usage: $0 <template.docx> <data.json> <output.docx>"
    exit 1
fi

TEMPLATE="$1"
DATA="$2"
OUTPUT="$3"
SCRIPT_DIR="$(dirname "$0")"
ENGINE="${SCRIPT_DIR}/../../target/release/template-engine"

# Render the template
"$ENGINE" "$TEMPLATE" -D "$DATA" -o "$OUTPUT"

if [ $? -ne 0 ]; then
    echo "Error: Template rendering failed"
    exit 1
fi

# Clean up empty rows
python3 "${SCRIPT_DIR}/cleanup_docx.py" "$OUTPUT"

echo "Generated: $OUTPUT"
