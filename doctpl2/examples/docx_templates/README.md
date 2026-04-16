# DOCX Template Examples

This directory contains example DOCX templates demonstrating the template engine's capabilities with Microsoft Word documents.

## Templates

### 1. Invoice Template (`invoice_template.docx`)

A professional invoice template featuring:
- Customer information fields
- **Loop** through line items in a table
- Calculated totals with number formatting
- Conditional notes section

**Sample data:** `invoice_data.json`

```bash
template-engine invoice_template.docx -D invoice_data.json -o invoice.docx
```

### 2. Sales Report Template (`sales_report_template.docx`)

A comprehensive sales report featuring:
- Executive summary with aggregated data
- **Nested loops** - departments containing employees
- Employee performance tables with formatting
- Loop variables (`loop.index`) for row numbering
- Array filter (`| length`) for counts

**Sample data:** `sales_report_data.json`

```bash
template-engine sales_report_template.docx -D sales_report_data.json -o report.docx
```

### 3. Meeting Minutes Template (`meeting_minutes_template.docx`)

Meeting documentation template featuring:
- Meeting details table
- Attendees table with **conditionals** (Present/Absent)
- Agenda items with **conditional decision display**
- Action items table with priority formatting (`| upper`)
- Conditional next meeting section

**Sample data:** `meeting_data.json`

```bash
template-engine meeting_minutes_template.docx -D meeting_data.json -o minutes.docx
```

## Template Features Demonstrated

### Loops
```jinja
{% for item in items %}
  <w:tr>
    <w:tc><w:p><w:r><w:t>{{ item.name }}</w:t></w:r></w:p></w:tc>
  </w:tr>
{% endfor %}
```

### Nested Loops
```jinja
{% for dept in departments %}
  <w:p><w:r><w:t>{{ dept.name }}</w:t></w:r></w:p>
  {% for emp in dept.employees %}
    <w:p><w:r><w:t>{{ emp.name }}</w:t></w:r></w:p>
  {% endfor %}
{% endfor %}
```

### Loop Variables
```jinja
{% for item in items %}
  {{ loop.index }}     {# 1-based index #}
  {{ loop.first }}     {# true for first item #}
  {{ loop.last }}      {# true for last item #}
{% endfor %}
```

### Conditionals
```jinja
{% if attendee.present %}Present{% else %}Absent{% endif %}
```

### Filters
```jinja
{{ price | format_number(2) }}    {# "1,234.56" #}
{{ status | upper }}              {# "HIGH" #}
{{ items | length }}              {# count of items #}
```

### Nested Object Access
```jinja
{{ customer.address.city }}
{{ departments[0].employees[0].name }}
```

## Creating Your Own DOCX Templates

1. Create your document in Microsoft Word
2. Type template expressions directly as text:
   - Variables: `{{ variable_name }}`
   - Loops: `{% for item in list %}` ... `{% endfor %}`
   - Conditionals: `{% if condition %}` ... `{% endif %}`
3. Save as .docx format

### Visible Control Flow Tags

The example templates use a **visible control flow** approach where loop and conditional tags appear in their own table rows (with yellow background):

| Item | Description | Qty |
|------|-------------|-----|
| `{% for item in items %}` | (yellow row) | |
| `{{ item.name }}` | `{{ item.description }}` | `{{ item.quantity }}` |
| `{% endfor %}` | (yellow row) | |

When you open the template in Word, you can see all the template syntax including loops and conditionals. After rendering, run the cleanup script to remove the empty control rows:

```bash
# Render and clean in one step
./render_template.sh invoice_template.docx invoice_data.json invoice_output.docx

# Or manually
template-engine invoice_template.docx -D invoice_data.json -o invoice_output.docx
python3 cleanup_docx.py invoice_output.docx
```

### Important Notes

- The template engine handles Word's XML fragmentation automatically
- Template expressions can span multiple text runs (e.g., if part is bold)
- Use proper XML escaping for special characters in data
- Tables work well with loops - each table row can be repeated
- Control flow tags in separate rows will produce empty rows after rendering - use `cleanup_docx.py` to remove them

## Output Files

After rendering, the following output files are generated:
- `invoice_output.docx`
- `sales_report_output.docx`
- `meeting_output.docx`

These can be opened in Microsoft Word, LibreOffice, or any DOCX-compatible application.
