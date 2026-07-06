import struct, os, subprocess

# Create a 32MB FAT32 disk image
IMG_SIZE = 32 * 1024 * 1024
SECTOR = 512
img = bytearray(IMG_SIZE)

# FAT32 boot sector (simplified)
# BPB
img[0:3] = b'\xEB\x58\x90'  # jmp + nop
img[3:11] = b'MSWIN4.1'     # OEM
struct.pack_into('<H', img, 11, SECTOR)  # bytes per sector
img[13] = 8                  # sectors per cluster
struct.pack_into('<H', img, 14, 32)     # reserved sectors
img[16] = 2                  # number of FATs
struct.pack_into('<H', img, 17, 0)      # root entries (0 for FAT32)
struct.pack_into('<H', img, 19, 0)      # total sectors 16 (0 for >32MB)
img[21] = 0xF8              # media type
struct.pack_into('<H', img, 22, 0)      # sectors per FAT (0 for FAT32)
struct.pack_into('<H', img, 24, 63)     # sectors per track
struct.pack_into('<H', img, 26, 255)    # heads
img[36:40] = b'FAT32'       # filesystem type
struct.pack_into('<I', img, 44, 2)      # root cluster
struct.pack_into('<H', img, 66, 1)      # FSInfo sector

total_sectors = IMG_SIZE // SECTOR
fat_sectors = 7680  # enough for 32MB with 4K clusters
struct.pack_into('<I', img, 32, total_sectors)  # total sectors 32

# Calculate layout
data_start = 32 + fat_sectors * 2  # reserved + 2 FATs
data_start_sectors = data_start

# Write boot signature
img[510:512] = b'\x55\xAA'

# FAT32 boot sector signature  
img[0x1FE:0x200] = b'\x55\xAA'

# Root directory cluster = 2, mark FAT entries
fat_offset = 32 * SECTOR
# Cluster 2 = root dir (end of chain: 0x0FFFFFF8)
struct.pack_into('<I', img, fat_offset + 2*4, 0x0FFFFFF8)
# Cluster 3 = GRUB core.img (we'll just mark it)
struct.pack_into('<I', img, fat_offset + 3*4, 0x0FFFFFF8)

# Create /BOOT directory entry in root dir (cluster 2)
root_dir = data_start * SECTOR
# "BOOT       " directory entry
entry = bytearray(32)
entry[0:11] = b'BOOT       '
entry[11] = 0x10  # directory
entry[26:28] = struct.pack('<H', 3)  # first cluster
struct.pack_into('<I', entry, 28, 0)  # size
img[root_dir:root_dir+32] = entry

# Create /BOOT/ANKH file
ankh_data = open(r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh', 'rb').read()
ankh_size = len(ankh_data)
ankh_clusters = (ankh_size + 4095) // 4096

# Write file content starting at cluster 4
content_start = data_start * SECTOR
for i in range(ankh_clusters):
    cluster_data = ankh_data[i*4096:(i+1)*4096]
    img[content_start + i*4096:content_start + i*4096 + len(cluster_data)] = cluster_data

# Create file entry in BOOT dir (cluster 3)
boot_dir_offset = content_start + (3 - 2) * 4096  # cluster 3 data
entry2 = bytearray(32)
entry2[0:11] = b'ANKH       '
entry2[11] = 0x20  # archive
entry2[26:28] = struct.pack('<H', 4)  # first cluster
struct.pack_into('<I', entry2, 28, ankh_size)
img[boot_dir_offset:boot_dir_offset+32] = entry2

# Build FAT chain for the kernel data
fat_entry = 4
for i in range(ankh_clusters - 1):
    struct.pack_into('<I', img, fat_offset + fat_entry * 4, fat_entry + 1)
    fat_entry += 1
struct.pack_into('<I', img, fat_offset + fat_entry * 4, 0x0FFFFFF8)  # end

# Now install GRUB boot sector
# We'll use a simpler approach: write GRUB's boot.img and core.img
# Actually, let's use grub-bios-setup or just write the MBR manually

# For now, let's write a minimal MBR that chains to GRUB
# Actually, the simplest approach: just write the raw boot.img from GRUB

# Write the disk
with open(r'D:\kerneltest1\ankh_disk.img', 'wb') as f:
    f.write(img)

print(f"Disk image created: {len(img)} bytes")
print(f"Kernel: {ankh_size} bytes, {ankh_clusters} clusters")
