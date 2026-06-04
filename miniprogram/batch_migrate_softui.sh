#!/bin/bash

# Batch update all miniprogram pages to use Soft UI design system
# This script updates JSON files to register components and WXSS files to import theme

echo "🎨 Starting Soft UI batch migration..."

# Counter
updated_json=0
updated_wxss=0

# Function to update JSON files
update_json() {
    local file="$1"
    
    # Check if file already has usingComponents
    if grep-q '"usingComponents"' "$file"; then
        # Check if soft components already registered
        if ! grep -q '"soft-card"' "$file"; then
            # Add soft components to existing usingComponents
            # Using perl for in-place JSON manipulation
            perl -i -0pe 's/"usingComponents":\s*\{/"usingComponents": {\n    "soft-card": "\/components\/soft-card\/index",\n    "soft-button": "\/components\/soft-button\/index",/g' "$file"
            echo "  ✓ Updated: $file (added to existing)"
            ((updated_json++))
        fi
    else
        # Add usingComponents section
        perl -i -0pe 's/\{/"{\n  "usingComponents": {\n    "soft-card": "\/components\/soft-card\/index",\n    "soft-button": "\/components\/soft-button\/index"\n  },/g' "$file"
        echo "  ✓ Updated: $file (new section)"
        ((updated_json++))
    fi
}

# Function to update WXSS files
update_wxss() {
    local file="$1"
    
    # Check if already imports soft-theme
    if ! grep -q "soft-theme.wxss" "$file"; then
        # Add import at the beginning
        echo "/* Soft UI Evolution */
@import '/styles/soft-theme.wxss';
$(cat "$file")" > "$file"
        echo "  ✓ Updated: $file"
        ((updated_wxss++))
    fi
}

# Update pkg_hq pages
echo ""
echo "📦 Processing pkg_hq pages..."
for file in /Users/luoposhan/workspace/edusaas/miniprogram/pkg_hq/pages/*/index.json; do
    if [ -f "$file" ]; then
        update_json "$file"
    fi
done

for file in /Users/luoposhan/workspace/edusaas/miniprogram/pkg_hq/pages/*/index.wxss; do
    if [ -f "$file" ]; then
        update_wxss "$file"
    fi
done

# Update pkg_hq sub-pages
for file in /Users/luoposhan/workspace/edusaas/miniprogram/pkg_hq/pages/*/*/index.json; do
    if [ -f "$file" ]; then
        update_json "$file"
    fi
done

for file in /Users/luoposhan/workspace/edusaas/miniprogram/pkg_hq/pages/*/*/index.wxss; do
    if [ -f "$file" ]; then
        update_wxss "$file"
    fi
done

# Update pkg_base pages
echo ""
echo "📦 Processing pkg_base pages..."
for file in /Users/luoposhan/workspace/edusaas/miniprogram/pkg_base/pages/*/index.json; do
    if [ -f "$file" ]; then
        update_json "$file"
    fi
done

for file in /Users/luoposhan/workspace/edusaas/miniprogram/pkg_base/pages/*/index.wxss; do
    if [ -f "$file" ]; then
        update_wxss "$file"
    fi
done

# Update pkg_base sub-pages
for file in /Users/luoposhan/workspace/edusaas/miniprogram/pkg_base/pages/*/*/index.json; do
    if [ -f "$file" ]; then
        update_json "$file"
    fi
done

for file in /Users/luoposhan/workspace/edusaas/miniprogram/pkg_base/pages/*/*/index.wxss; do
    if [ -f "$file" ]; then
        update_wxss "$file"
    fi
done

# Update pkg_teacher pages (if exists)
if [ -d "/Users/luoposhan/workspace/edusaas/miniprogram/pkg_teacher" ]; then
    echo ""
    echo "📦 Processing pkg_teacher pages..."
    for file in /Users/luoposhan/workspace/edusaas/miniprogram/pkg_teacher/pages/*/index.json; do
        if [ -f "$file" ]; then
            update_json "$file"
        fi
    done
    
    for file in /Users/luoposhan/workspace/edusaas/miniprogram/pkg_teacher/pages/*/index.wxss; do
        if [ -f "$file" ]; then
            update_wxss "$file"
        fi
    done
fi

# Update pkg_finance pages (if exists)
if [ -d "/Users/luoposhan/workspace/edusaas/miniprogram/pkg_finance" ]; then
    echo ""
    echo "📦 Processing pkg_finance pages..."
    for file in /Users/luoposhan/workspace/edusaas/miniprogram/pkg_finance/pages/*/index.json; do
        if [ -f "$file" ]; then
            update_json "$file"
        fi
    done
    
    for file in /Users/luoposhan/workspace/edusaas/miniprogram/pkg_finance/pages/*/index.wxss; do
        if [ -f "$file" ]; then
            update_wxss "$file"
        fi
    done
fi

# Summary
echo ""
echo "✅ Migration complete!"
echo "  📝 Updated JSON files: $updated_json"
echo "  🎨 Updated WXSS files: $updated_wxss"
echo ""
echo "🎉 All pages now use Soft UI design system!"
