# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
"""A synthetic voice for the test between two nodes (run.sh): a 440 Hz tone of 2 s, encoded in
AAC-LC 16 kHz mono (raw frames of 1024 samples, base64), the format of B2's live voice.

Chromium on Linux has no AAC encoder: the page gets these frames instead of its
microphone's. Made with:

    ffmpeg -f lavfi -i "sine=frequency=440:duration=2:sample_rate=16000" -ac 1 \\
        -c:a aac -b:a 16k -f adts tone.aac

then the ADTS headers removed.
"""

FRAMES = [
    "3gIATGF2YzYwLjMxLjEwMgACRKFaYOkVSu6+z604omSpLlSkJINHZhzFmG2sVxLFdJaN0lxbmLYujtwxaMZinmeqZylnFSmnhOIfw9Rwtt+/1NAX9wd1rcrNyrWq3O62uu2ttUzps6a1NamtMtMlMlMlElEtElAwMDAwMDAwMDAwMDAwMDIgYGBgYGBgYGRGzZs2DIkUsssssssssssssssssssssssssssssssssssssssssssssssssssssvA=",
    "AQSW2hlzZcsiwm1CTCbicP/7n/f61q5rVc//8v/X8Rq3Dn/+r/7fqal3ff//L/z/c1JxYS8btMwvS8888EvJDBIvRVhcs2Dx87F5Hl7z2luPffzt3UzvTzvTzvc0706lPJnOdTz3NVSrCXuz96jn357P30IQgIGEQpLqRYwZSNFKkjqkGCbpIJugwTdBgkJyBrLt20SOrhJXX41V+hpH24HO4RmlMDAwMSHMg2ah2fA=",
    "AOzwrWwyiYnPfP6c/xn+nld1mo0uS0XqpOBS317+l9mf0i/Xc6i9Z+o905dULm86/1NTqajyF24j5ylduGyan+tFmpN+25qpp1OJRdsYxWCtKUWx6/Nj4TIVeGEjuB/Hw2Pf30DJ8NjP76Bk+Mwz++gP/GYO++hD/xmC85A/wA17kB45hZ7+4Pk+An32gfHwxOj3B/jxrP6KE/hz+i9FhLpXMcA=",
    "AOQwrUhDYoTM64r+K//rV//5141d+Lvm+fOt+vipWu7lBqYWppnqeaecPSXnPnX122umfr3yKZhYmFiYUxwAUZ1DWAFQAp6MXcwu52uZKElQkJtCe9WE33RaCfjN2VZzaTBFYisY3hQc5KB4hwEzEzEUzQTi0SLKYnhBaKwUcA==",
    "AOIwoHZYGQ1mkv14//b/j//xxqq47lZeprfr476VatBplpmdNttjbZudm4lGubs2zV0vp8r3heuAL9LAP0FwBx8V96/eLefefeoo10YGoUYgVYvYZDISL92hYAuBQXkIDYdUiwSK/OTnkIDkGAsKCOQ58BXAXkOAYDyAHGBchIroOA==",
    "AOYwmFRLIwjcpDG1OP0f/2f6//97lU5vcm/ieMu5pbcDsB2329G8A90FN4Dtftg5DNgzYGzIB6pdGf+NOgGf5sjN2O9gcbBlZccLB3Lrd4uRXSgsYWY5JFdMEGQisbKcFeIvYug4BkNhQevkOfAX7E/EfnDE8Ao8KDSDfOA=",
    "AOIwqNY2GblCZmm+5//m9v//VcVl1zeVq/r374rWaynAatpFtZbNZe1YnJZHOqGpWWzMWUC9V2vNRwBlz0TOBtgGUbmiLu7se2nuxwvrZ2kbW08Ot0JKK6WNnMSZ5RIvfo8L3Sxs5B4RRODj4yPEWMDKY0z3U4t8QaphebgL9xUN44A=",
    "AOgwqNZEIbFO46r87//s/0//+6zWXVZlTj28eurlS+euQZNEmlKprV+u7113l35Otdt7ctXEriVzg8AcX8Lk9eAZtq6PW0+X0lVvuf+X5NoYCl53iiMyy22+ItYwpHlki6cFTEkYmc5iZ5+0ccBoLDIYCw7+A58Bz2EBkOwPbAsOqRYAScA=",
    "AOQwiDRbIgzWqV6n2n/97+v//7XOtd5dq5+nc1M0jMDyRBxEsyTkK/lnW+A5WYNpG8hJyAwBru07nEl4BTkZtDW0NbkTgZEDA75EAaUIqp4GU8ZnOWQXILEHgneHbA1I5wV59orQvIvId4cQ3AngOfAX6heQ9QYD6pFB3wLAFWc=",
    "AN4wrSw1QbVOPmv/9fH//mtKlVrxNX58eOqWlVBBoLEna7na7nh3O2JRHkbMu/uZXMldzlczlcyAAZ88/kDgBYUcwJy66zrprpJnZzKrqqUzIQEhykdASEh6RMRbCiVWYo7xVOL5E7qxBIxpHsXf7r2hBuzE74WiqF3A",
    "AN4wqNYoIdS88b//pfb//z7Irea3pft798TJxN55DZrHRsdGx1dsWN17XePaDoWuqoR+fVy1U4AEvTvbDwAV1bGJzrXOilElElEiCUbmcextc4isY2QizHqiZQgEVirOXIvcTiEUyCZ7jv918iQZiDIEotMN84A=",
    "AOQwiDRbKaFcu577//p+///7U3VJr1PM49ePitXz13xQGoMAdbHtG85t/CZ3tBt4ZtDZgsEAbkmJ5dXAGLzBB2iDuhmkTpE6DpnOxplSLQO63JBMv8LCBQVIQEhAbDECgQP09A59IcBfxDiFBYe/kPLsg89BAdodgfRImB75FwAXs4A=",
    "AOIwrUhTWp3lnv3//g/f//1eaqSs8Ti9b28437dyBpamFiuW5rl4+uXKWidFci31nnVyjAnbAkKkhHADMZkMJ8AyzS0cuaAuZvqX0Yl9GBkV4ELXtTXr2z2fJp4HmiKR6ikUSKpVeYMbvHlHejLz6A8RdCrDmFgDPjJ5cIOPoCA6A5B2wKCJFwAORw==",
    "AOAwqNY2IbVCZjW/mv/7Hf//nW9Fd654k8/Oamt6hQatp2Oax0bTbblW27dlOhY3HElLSiSiXIAmn4EromoBVMhP1xfb1cNEjO0jOwM7DSKbPLSiuQZCDOeUSCUQizkGeDSSOPgK7RYxJEEjnO/F65BrHdeFAZ4LhquA",
    "AOgwhDRbIwjc519PW//+XP//7VTm+bqbr6bjv63JJQrUAMiaoj4yt9g0PbNvUT9Yj1CtQUAI/V5WA8gGaJjijrijjfC3nPLCwsPC8HJIrpVTMaxzkoKJFjA9MO69Niqkbu/k3csMw2BmKygIHTAxyG/SDEOSGhRn5bFyOLJee0WFbTg=",
    "AOQwqUwzap3F171//j+P/+8XSuUq6k76ZxmrAaMhMZKRrz7sWw79uvqXKeZd5TVG+qMFAwTqKJHn+8ARRdy2XBVGpX8kl110xfXS+0jI9zFT7WjutM7rMQZjyaZQgolVMwvAi2UoHgHAKDoDrCAsO+Agc9iugR7A6A+yBuBiBzgXIvJw",
    "AN4wqNY2ILVCJjjn5z/+pv//3XCZvXdTTjnes6gqhPTuKjZ6dnpHj3WfPvgdK23KttKYqlJoyUcAIeRZUJNACyoa6nDokaSaSbBnZ6HZ2Vneoi9qU1iKR4EiakAioYWKCYX4QXkWSzM5dli1EWRLC2mZigmpFpCzgA==",
    "AOIwqNYqGb1CZk6n23//V/j//f5bVnDteqvvgq73fACBHJcuC1NrtGh5Z/H3j4v4hXC08YrULwQBQkwMalAGPrD+orcZY1C8gsTa2qxkbRF8odx52YEjmEWgkDAynoXfOYnBz8BewKpFEjyJF6xBqmN4JVI/Vncblw==",
    "AOIwqNY3w4Z45//y/4//hrUm64ysuVe+ueKl5x4Bk0Syrteru5W23Zrm1lyWq6tfzHupTZjsMAB66lFAMa3Htl07r3b92+t9XVVdXONFwEi+BBuxF0GYZhrwKCoFAgVYZB0ByJFwLDp7aRzBIaQZhmGUFdAJG7RFYi9IOQHrUNWRrQEhAoc=",
    "AOQwrRA0EtHm6/av/6z/+PjWJvU9Spx3XnnhJWsDS1OVatm2rZ0dzTxdzT2tqDurunvJKmQrSVaSnwBFy1RaW2WGtxps7FnVLU1pmkDA3jAxOviOaRArxkz6IJ7Q2EhiBQAqABASHMO6RYWHl2CsBQcg2GAsOMhAqxWg5B1B9+BxDUhwFSEH",
    "AOIwqNYoILFGZluv6z/+n+f//vVSq51mX4+Mvv43qVVwAQpRS1ctbyoeEq/VLn7B82Q5ALWL1hQAnn8G9l4B7nPtLfmZ7EcgshN58x3n9XPk85F40sKpoYiZBYiGZU6w9diYFh+HYOOhZLx2coyxbRFokW7PQPMRbTvntUjWcA==",
    "ANowrUt2/M/av/+Vf/+4vd9vObzreqsq1ganbDnaxMKks4dmXM3PM9eS+afW3pm3m+3G+oIgB7rs3pwwBliv44b7cb7Az48+Ljzq/fdXVUq0BAqw9Ul/EOsLCJFgkICBWA6Q6A6YHELgvyoVwCA2Gw0FQNSEBwF7F9wcw7JHMMQK4CoFycA=",
    "AOgwrSxDap3xWv6P/6uf/+5rnU7usrfm+74pxlb9uQmSokttWzbUY09bNtZh1N5z9S/OplyZKmSnhABD5TQAVQApqKupp8MNGGOGPczs8OzsRvzNGKLztLC3JjSKplk4hFnIPCg5hF5bF5DIrvDoCQoOYIFwEhIcQ+uBMCYFQEBJwA==",
    "AOQwqNYoGb1EZXUn8T/+n8///uJW8rptXW7zVOub3v2BRKol+fYbE3q86V41qvHk/IOTBZC9YvBAEnTHbLwAenzNHWaOsrokeIWx8LaptTKEXrxl471zAznJTi0kyyeBkPGeHBzkovLpF0HIX8A6TEmeTIvtkjOVSKJRexIt24A=",
    "AOIwoNZFiZmqes//qev//1yqnN34vqqc/G7nPW5sMpUUqNlY6Sz3vH4nfp1/Ul70mwlyJawBuTozMIoBfccQNyOduN1B1dfUurqN3TcFUCBeReQ6QsJD3yKgWFgkMBYfOBygXAqB5eqS/Eap3HmyqZ82ReeEWsUeHBjSKEV3",
    "AOowrSxFcZnXl+fH/9N//I1vTK497i9ut63wk2EqY6mdrudsZcW8bdw9xZh5m+4/bml3RV3JUyUcAUp2FY522AWzGUFavJjbjhjhrdnatHZ6RbGW5EDnQeoV1BQZDqkUFgkAQGQ7g7pEwKDn6pK7RcxrGBI5JF6yeBuT0LzEXLXgoRVc",
    "ANwwqNZEGbVCZky/0n/9v+////rdcOeN83XWXvW/OL760Grauv0bTVm5vsNVattN61H6bguU5lS1oQA48HBu5eAR4+2w8vhtvh56lHLKZllU0iLzxLCzFUzlpQVILlGUqzwUSOf5ScbEjAuRSPYkXtCC5ieagonB7BM3jg==",
    "AOAwqNZHoYzp87//u/b//ve5deOt7nTfGRrL1zAGFvhRpsxjbtXzTZ7r1PxHu6SjkKNgzMOgDM8/3PtR4A15c8iROIOdAx6mvgq6vK6t0rXcBIcwrMICgoOJIuBYIFgxDSDcGMjKBUDP2oK4YQKxCAsM4K42wNo3YpVbwwvyYuYnF7BMs4A=",
    "AOIwrSxDaoTM6m/y//rZ//5uZw71XN1PPjfS73rmWGppcTTT1s4lDc/aR3FxrS1G4ln1EopkrEwphABRnUPxioARlBWph6+7rrpra1nZwJnZ5n6TUi85T8ZuyrObSYSgEVjG7xpEFeMl8BnPGXKJnzhFuyKZid4qRaCZRw==",
    "AN4wqNZEIalIJS3y//tf8f/+Pb39s8+NX76zXVe/1zqmXWg2avSlU+v1dprjcst41lvIuQy1MNC3cLduAC/SwD9BcATWaPK6/zQ+8TTTTdwuBc2cyL5FP+Q8+KLFU4qkQoudIffIxAsPP9UnOhdBgO0KFgqlhYiDPBdQskelwA==",
    "AQZQqLZUaSmO9v2/T/z3nVRd2kki9+SZ0NryuPGkLJtG0ZRGE1+fzva9rn1czIduf6CAikELtjcH6i3K/eKMcfsNtuSeIJBGhYMR/8//nn4AAAYtDw9bgAApw8PPuAADDjw9txAApx4e24gAYFnz3jDaBJ8/mMLwAOseHhtRJ894P9rhJ84wf7bST17wBKAgD7fb7CT570H4",
    "AQSXsguiosTbdnLjcB4//tfv+PPEtxP/9F/+dgT/T/+l/zASAmuKvEx33XsX0tja2IqCioiioiioKIxQBBEKgCgOEHUI6Y/XRoOTSf8OWUUH1PZ4f+/74ff+/Dw+vP/14f/r/+fDp/TwOn9P6eSVBInhomrHzVqmk3mmxbFmZmZmZmZmZm4=",
    "ARiBtHA=",
]
