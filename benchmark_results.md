


# WITHOUT USING TOKIO TASKS FOR REQUESTS 


#### command 
dnsperf -s 127.0.0.1 -p 5300 -d query.txt -l 10 -Q 1000

#### result
DNS Performance Testing Tool
Version 2.15.0

[Status] Command line: dnsperf -s 127.0.0.1 -p 5300 -d query.txt -l 10 -Q 1000
[Status] Sending queries (to 127.0.0.1:5300)
[Status] Started at: Tue Feb 24 23:00:43 2026
[Status] Stopping after 10.000000 seconds
[Status] Testing complete (time limit)

Statistics:

  Queries sent:         639
  Queries completed:    639 (100.00%)
  Queries lost:         0 (0.00%)

  Response codes:       NOERROR 355 (55.56%), NXDOMAIN 284 (44.44%)
  Average packet size:  request 29, response 46
  Run time (s):         11.500089
  Queries per second:   55.564787

  Average Latency (s):  1.694275 (min 0.036606, max 3.040604)
  Latency StdDev (s):   0.532671






