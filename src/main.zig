const std = @import("std");
const address = @import("address.zig");
const rollup = @import("rollup.zig");

const log = std.log.scoped(.zoggers);

pub fn main() !void {
    var gpa = std.heap.GeneralPurposeAllocator(.{}){};
    defer {
        switch (gpa.deinit()) {
            .ok => {},
            .leak => log.err("allocator detected a leak", .{}),
        }
    }
    const allocator = gpa.allocator();

    const address_book = try address.AddressBook.init(allocator);
    log.info("loaded Cartesi address book, ERC20 portal 0x{any}", .{
        fmtSliceHexLower(address_book.ERC20Portal[0..]),
    });

    var client = try rollup.Client.init(allocator);
    defer client.deinit();

    var next_status: rollup.Status = .accept;

    while (true) {
        var outcome = try client.finish(next_status);
        defer outcome.deinit(allocator);

        switch (outcome) {
            .no_request => {},
            .advance_state => |advance| {
                next_status = .accept;
                handleAdvance(&advance) catch |err| {
                    log.err("advance handler failed: {s}", .{@errorName(err)});
                    next_status = .reject;
                };
            },
            .inspect_state => |inspect| {
                next_status = .accept;
                handleInspect(&inspect) catch |err| {
                    log.err("inspect handler failed: {s}", .{@errorName(err)});
                    next_status = .reject;
                };
            },
        }
    }
}

fn handleAdvance(request: *const rollup.AdvanceRequest) !void {
    log.info(
        "advance epoch={d} input={d} sender=0x{any} payload_bytes={d}",
        .{
            request.metadata.epoch_index,
            request.metadata.input_index,
            fmtSliceHexLower(request.metadata.msg_sender[0..]),
            request.payload.len,
        },
    );

    if (request.payload.len > 0) {
        log.info("advance payload hex=0x{any}", .{fmtSliceHexLower(request.payload)});
    }
}

fn handleInspect(request: *const rollup.InspectRequest) !void {
    log.info("inspect payload_bytes={d}", .{request.payload.len});
    if (request.payload.len > 0) {
        log.info("inspect payload hex=0x{any}", .{fmtSliceHexLower(request.payload)});
    }
}

const HexSliceLowerFormatter = struct {
    bytes: []const u8,

    pub fn format(self: HexSliceLowerFormatter, comptime _: []const u8, _: std.fmt.FormatOptions, writer: anytype) !void {
        const lut = "0123456789abcdef";
        var buf: [2]u8 = undefined;

        for (self.bytes) |byte| {
            buf[0] = lut[byte >> 4];
            buf[1] = lut[byte & 0x0F];
            try writer.writeAll(&buf);
        }
    }
};

fn fmtSliceHexLower(bytes: []const u8) HexSliceLowerFormatter {
    return .{ .bytes = bytes };
}
