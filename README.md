# random_log_validator
A random log validator for my worK purpaces

## USAGE
just run `rlv` for gui

and for cli pass commend line argument
```
$ rlv -h
USAGE: target\debug\rlv.exe <OPTIONS> [file_path]
     OPTIONS:
             -r    validate random log file.
             -s    validate screen log file.
             -w    won't check wins for validate random log.
             -h    help
```

## Example Logs:
- screen log:
```log
174;R:23:26,B:122:170,B:120:170,B:125:182,B:105:164,B:117:172,RS:30:31#0;B:8:101,B:103:110,B:94:107,B:6:118,B:12:100,W:0:3#0;#0
```
- random log
```json
{
"spin_0": {
"S": [
	[ "H3", "H1", "WD", "H2", "L1"],
	[ "H4", "H3", "L1", "H2", "L4"],
	[ "H1", "L3", "L2", "H2", "H3"],
	[ "H3", "L3", "H2", "H2", "H1"]
],
"T": "B"
}

}
============ Round 1 ============
```

# LICENSE
This code is under GPL-2.0 licence
