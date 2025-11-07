const std = @import("std");

const Allocator = std.mem.Allocator;
const testing = std.testing;

pub fn encodePrefixedLower(allocator: Allocator, bytes: []const u8) ![]u8 {
    const prefix_len: usize = 2;
    const hex_len = try std.math.mul(usize, bytes.len, 2);
    const result = try allocator.alloc(u8, prefix_len + hex_len);
    result[0] = '0';
    result[1] = 'x';

    if (bytes.len == 0) return result;
    const lut = "0123456789abcdef";
    for (bytes, 0..) |byte, idx| {
        const offset = prefix_len + idx * 2;
        result[offset] = lut[byte >> 4];
        result[offset + 1] = lut[byte & 0x0F];
    }
    return result;
}

pub const SliceLowerFormatter = struct {
    bytes: []const u8,

    pub fn format(self: SliceLowerFormatter, comptime _: []const u8, _: std.fmt.FormatOptions, writer: anytype) !void {
        const lut = "0123456789abcdef";
        var buf: [2]u8 = undefined;

        for (self.bytes) |byte| {
            buf[0] = lut[byte >> 4];
            buf[1] = lut[byte & 0x0F];
            try writer.writeAll(&buf);
        }
    }
};

pub fn fmtSliceLower(bytes: []const u8) SliceLowerFormatter {
    return .{ .bytes = bytes };
}

test "encodePrefixedLower encodes payloads" {
    const allocator = testing.allocator;
    const data = [_]u8{ 0x00, 0xAB, 0xCD };
    const encoded = try encodePrefixedLower(allocator, &data);
    defer allocator.free(encoded);
    try testing.expectEqualStrings("0x00abcd", encoded);
}

test "encodePrefixedLower handles empty slices" {
    const allocator = testing.allocator;
    const encoded = try encodePrefixedLower(allocator, &[_]u8{});
    defer allocator.free(encoded);
    try testing.expectEqualStrings("0x", encoded);
}
