#!/usr/bin/env python3
"""
Batch migrate all miniprogram pages to Soft UI design system
Updates JSON files to register components and WXSS files to import theme
"""

import os
import json
import re
from pathlib import Path

# Configuration
MINIPROGRAM_ROOT = Path("/Users/luoposhan/workspace/edusaas/miniprogram")
SOFT_COMPONENTS = {
    "soft-card": "/components/soft-card/index",
    "soft-button": "/components/soft-button/index"
}
THEME_IMPORT = '/* Soft UI Evolution */\n@import \'/styles/soft-theme.wxss\';\n\n'

# Counters
updated_json = 0
updated_wxss = 0
skipped = 0

def update_json_file(json_path):
    """Update JSON file to register Soft UI components"""
    global updated_json, skipped
    
    try:
        with open(json_path, 'r', encoding='utf-8') as f:
            data = json.load(f)
        
        # Check if components already registered
        if 'usingComponents' in data:
            if 'soft-card' in data['usingComponents']:
                print(f"  ⏭️  Skipped (already has soft-card): {json_path.relative_to(MINIPROGRAM_ROOT)}")
                skipped += 1
                return
            # Add to existing
            data['usingComponents'].update(SOFT_COMPONENTS)
        else:
            # Create new
            data['usingComponents'] = SOFT_COMPONENTS
        
        # Write back
        with open(json_path, 'w', encoding='utf-8') as f:
            json.dump(data, f, ensure_ascii=False, indent=2)
        
        print(f"  ✅ Updated JSON: {json_path.relative_to(MINIPROGRAM_ROOT)}")
        updated_json += 1
        
    except Exception as e:
        print(f"  ❌ Error updating {json_path}: {e}")

def update_wxss_file(wxss_path):
    """Update WXSS file to import Soft UI theme"""
    global updated_wxss, skipped
    
    try:
        with open(wxss_path, 'r', encoding='utf-8') as f:
            content = f.read()
        
        # Check if already imports theme
        if 'soft-theme.wxss' in content:
            print(f"  ⏭️  Skipped (already imports theme): {wxss_path.relative_to(MINIPROGRAM_ROOT)}")
            skipped += 1
            return
        
        # Add import at the beginning
        new_content = THEME_IMPORT + content
        
        with open(wxss_path, 'w', encoding='utf-8') as f:
            f.write(new_content)
        
        print(f"  ✅ Updated WXSS: {wxss_path.relative_to(MINIPROGRAM_ROOT)}")
        updated_wxss += 1
        
    except Exception as e:
        print(f"  ❌ Error updating {wxss_path}: {e}")

def process_directory(dir_path):
    """Process all index.json and index.wxss files in directory"""
    json_file = dir_path / "index.json"
    wxss_file = dir_path / "index.wxss"
    
    if json_file.exists():
        update_json_file(json_file)
    
    if wxss_file.exists():
        update_wxss_file(wxss_file)

def main():
    print("🎨 Starting Soft UI batch migration...\n")
    
    # Process pkg_hq pages
    print("📦 Processing pkg_hq pages...")
    pkg_hq = MINIPROGRAM_ROOT / "pkg_hq" / "pages"
    if pkg_hq.exists():
        for item in pkg_hq.rglob("*"):
            if item.is_dir() and (item / "index.json").exists():
                process_directory(item)
    
    # Process pkg_base pages
    print("\n📦 Processing pkg_base pages...")
    pkg_base = MINIPROGRAM_ROOT / "pkg_base" / "pages"
    if pkg_base.exists():
        for item in pkg_base.rglob("*"):
            if item.is_dir() and (item / "index.json").exists():
                process_directory(item)
    
    # Process pkg_teacher pages
    print("\n📦 Processing pkg_teacher pages...")
    pkg_teacher = MINIPROGRAM_ROOT / "pkg_teacher" / "pages"
    if pkg_teacher.exists():
        for item in pkg_teacher.rglob("*"):
            if item.is_dir() and (item / "index.json").exists():
                process_directory(item)
    
    # Process pkg_finance pages
    print("\n📦 Processing pkg_finance pages...")
    pkg_finance = MINIPROGRAM_ROOT / "pkg_finance" / "pages"
    if pkg_finance.exists():
        for item in pkg_finance.rglob("*"):
            if item.is_dir() and (item / "index.json").exists():
                process_directory(item)
    
    # Process pkg_customer pages
    print("\n📦 Processing pkg_customer pages...")
    pkg_customer = MINIPROGRAM_ROOT / "pkg_customer"
    if pkg_customer.exists():
        for item in pkg_customer.rglob("*"):
            if item.is_dir() and (item / "index.json").exists():
                process_directory(item)
    
    # Summary
    print("\n" + "="*60)
    print("✅ Migration complete!")
    print(f"  📝 Updated JSON files: {updated_json}")
    print(f"  🎨 Updated WXSS files: {updated_wxss}")
    print(f"  ⏭️  Skipped (already migrated): {skipped}")
    print(f"  📊 Total processed: {updated_json + updated_wxss + skipped}")
    print("="*60)
    print("\n🎉 All pages now use Soft UI design system!")

if __name__ == "__main__":
    main()
