"""Patch kernel binary into existing bootable ISO without rebuilding boot records."""
import pycdlib
import shutil
import os

iso_path = r"E:\vmtest\kerneltest1\ankh_boot3.iso"
kernel_path = r"E:\vmtest\kerneltest1\target\x86_64-unknown-none\release\ankh"
output_path = r"E:\vmtest\kerneltest1\ankh_patched.iso"

iso = pycdlib.PyCdlib()
iso.open(iso_path)

# List ALL files in ISO
print("All files in ISO:")
for record in iso.list_rr_extensions():
    pass  # skip

# Walk the ISO
for dirname, dirlist, filelist in iso.walk(iso_path="/"):
    for f in filelist:
        full = os.path.join(dirname, f)
        print(f"  {full}")

iso.close()
