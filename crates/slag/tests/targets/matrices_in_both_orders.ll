target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.Held = type { [24 x i32] }
%"class.RWStructuredBuffer<Held>" = type { %struct.Held }
%dx.types.Handle = type { i8* }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }
%dx.types.ResRet.i32 = type { i32, i32, i32, i32, i32 }

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32, %dx.types.Handle, i32, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32, %dx.types.Handle, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.bufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8) #2

; Function Attrs: nounwind
declare void @dx.op.bufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8) #2

define void @calculate() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = alloca [12 x float], align 4
  %3 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %4 = call i32 @dx.op.threadId.i32(i32 93, i32 1)  ; ThreadId(component)
  %5 = call i32 @dx.op.threadId.i32(i32 93, i32 2)  ; ThreadId(component)
  %6 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %1, i32 %3, i32 0)  ; BufferLoad(srv,index,wot)
  %7 = extractvalue %dx.types.ResRet.f32 %6, 0
  %8 = extractvalue %dx.types.ResRet.f32 %6, 1
  %9 = extractvalue %dx.types.ResRet.f32 %6, 2
  %10 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %1, i32 %3, i32 12)  ; BufferLoad(srv,index,wot)
  %11 = extractvalue %dx.types.ResRet.f32 %10, 0
  %12 = extractvalue %dx.types.ResRet.f32 %10, 1
  %13 = extractvalue %dx.types.ResRet.f32 %10, 2
  %14 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %1, i32 %3, i32 24)  ; BufferLoad(srv,index,wot)
  %15 = extractvalue %dx.types.ResRet.f32 %14, 0
  %16 = extractvalue %dx.types.ResRet.f32 %14, 1
  %17 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %1, i32 %3, i32 32)  ; BufferLoad(srv,index,wot)
  %18 = extractvalue %dx.types.ResRet.f32 %17, 0
  %19 = extractvalue %dx.types.ResRet.f32 %17, 1
  %20 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %1, i32 %3, i32 40)  ; BufferLoad(srv,index,wot)
  %21 = extractvalue %dx.types.ResRet.f32 %20, 0
  %22 = extractvalue %dx.types.ResRet.f32 %20, 1
  %23 = call %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32 68, %dx.types.Handle %1, i32 %3, i32 48)  ; BufferLoad(srv,index,wot)
  %24 = extractvalue %dx.types.ResRet.i32 %23, 0
  %25 = extractvalue %dx.types.ResRet.i32 %23, 1
  %26 = extractvalue %dx.types.ResRet.i32 %23, 2
  %27 = call %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32 68, %dx.types.Handle %1, i32 %3, i32 60)  ; BufferLoad(srv,index,wot)
  %28 = extractvalue %dx.types.ResRet.i32 %27, 0
  %29 = extractvalue %dx.types.ResRet.i32 %27, 1
  %30 = extractvalue %dx.types.ResRet.i32 %27, 2
  %31 = call %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32 68, %dx.types.Handle %1, i32 %3, i32 72)  ; BufferLoad(srv,index,wot)
  %32 = extractvalue %dx.types.ResRet.i32 %31, 0
  %33 = extractvalue %dx.types.ResRet.i32 %31, 1
  %34 = call %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32 68, %dx.types.Handle %1, i32 %3, i32 80)  ; BufferLoad(srv,index,wot)
  %35 = extractvalue %dx.types.ResRet.i32 %34, 0
  %36 = extractvalue %dx.types.ResRet.i32 %34, 1
  %37 = call %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32 68, %dx.types.Handle %1, i32 %3, i32 88)  ; BufferLoad(srv,index,wot)
  %38 = extractvalue %dx.types.ResRet.i32 %37, 0
  %39 = extractvalue %dx.types.ResRet.i32 %37, 1
  %40 = fadd fast float %7, %15
  %41 = fadd fast float %8, %18
  %42 = fadd fast float %9, %21
  %43 = fadd fast float %11, %16
  %44 = fadd fast float %12, %19
  %45 = fadd fast float %13, %22
  %46 = fmul fast float %15, %7
  %47 = fmul fast float %18, %8
  %48 = fmul fast float %21, %9
  %49 = fmul fast float %16, %11
  %50 = fmul fast float %19, %12
  %51 = fmul fast float %22, %13
  %52 = fsub fast float %40, %46
  %53 = fsub fast float %41, %47
  %54 = fsub fast float %42, %48
  %55 = fsub fast float %43, %49
  %56 = fsub fast float %44, %50
  %57 = fsub fast float %45, %51
  %58 = fadd fast float %52, %15
  %59 = fadd fast float %53, %18
  %60 = fadd fast float %54, %21
  %61 = fadd fast float %55, %16
  %62 = fadd fast float %56, %19
  %63 = fadd fast float %57, %22
  %64 = icmp eq i32 %4, 0
  br i1 %64, label %66, label %65

; <label>:65                                      ; preds = %0
  br label %66

; <label>:66                                      ; preds = %65, %0
  %67 = phi float [ %15, %0 ], [ %58, %65 ]
  %68 = phi float [ %18, %0 ], [ %59, %65 ]
  %69 = phi float [ %21, %0 ], [ %60, %65 ]
  %70 = phi float [ %16, %0 ], [ %61, %65 ]
  %71 = phi float [ %19, %0 ], [ %62, %65 ]
  %72 = phi float [ %22, %0 ], [ %63, %65 ]
  %73 = add i32 %24, %32
  %74 = add i32 %25, %35
  %75 = add i32 %26, %38
  %76 = add i32 %28, %33
  %77 = add i32 %29, %36
  %78 = add i32 %30, %39
  %79 = icmp slt i32 %32, %73
  %80 = icmp slt i32 %35, %74
  %81 = icmp slt i32 %38, %75
  %82 = icmp slt i32 %33, %76
  %83 = icmp slt i32 %36, %77
  %84 = icmp slt i32 %39, %78
  %85 = select i1 %79, i32 %32, i32 %73
  %86 = select i1 %80, i32 %35, i32 %74
  %87 = select i1 %81, i32 %38, i32 %75
  %88 = select i1 %82, i32 %33, i32 %76
  %89 = select i1 %83, i32 %36, i32 %77
  %90 = select i1 %84, i32 %39, i32 %78
  %91 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 0
  store float %67, float* %91, align 4
  %92 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 1
  store float %68, float* %92, align 4
  %93 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 2
  store float %69, float* %93, align 4
  %94 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 3
  store float %70, float* %94, align 4
  %95 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 4
  store float %71, float* %95, align 4
  %96 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 5
  store float %72, float* %96, align 4
  %97 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 6
  store float %7, float* %97, align 4
  %98 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 7
  store float %8, float* %98, align 4
  %99 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 8
  store float %9, float* %99, align 4
  %100 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 9
  store float %11, float* %100, align 4
  %101 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 10
  store float %12, float* %101, align 4
  %102 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 11
  store float %13, float* %102, align 4
  %103 = urem i32 %5, 2
  %104 = mul i32 %103, 6
  %105 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %104
  %106 = load float, float* %105, align 4
  %107 = add i32 %104, 1
  %108 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %107
  %109 = load float, float* %108, align 4
  %110 = add i32 %104, 2
  %111 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %110
  %112 = load float, float* %111, align 4
  %113 = add i32 %104, 3
  %114 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %113
  %115 = load float, float* %114, align 4
  %116 = add i32 %104, 4
  %117 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %116
  %118 = load float, float* %117, align 4
  %119 = add i32 %104, 5
  %120 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %119
  %121 = load float, float* %120, align 4
  %122 = fsub fast float %106, %58
  %123 = fsub fast float %109, %59
  %124 = fsub fast float %112, %60
  %125 = fsub fast float %115, %61
  %126 = fsub fast float %118, %62
  %127 = fsub fast float %121, %63
  store float %122, float* %105, align 4
  store float %123, float* %108, align 4
  store float %124, float* %111, align 4
  store float %125, float* %114, align 4
  store float %126, float* %117, align 4
  store float %127, float* %120, align 4
  %128 = load float, float* %91, align 4
  %129 = load float, float* %92, align 4
  %130 = load float, float* %93, align 4
  %131 = load float, float* %94, align 4
  %132 = load float, float* %95, align 4
  %133 = load float, float* %96, align 4
  %134 = sitofp i32 %73 to float
  %135 = sitofp i32 %74 to float
  %136 = sitofp i32 %75 to float
  %137 = sitofp i32 %76 to float
  %138 = sitofp i32 %77 to float
  %139 = sitofp i32 %78 to float
  %140 = fadd fast float %128, %134
  %141 = fadd fast float %129, %135
  %142 = fadd fast float %130, %136
  %143 = fadd fast float %131, %137
  %144 = fadd fast float %132, %138
  %145 = fadd fast float %133, %139
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 %3, i32 0, float %140, float %141, float %142, float undef, i8 7)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 %3, i32 12, float %143, float %144, float %145, float undef, i8 7)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 %3, i32 24, float %67, float %70, float undef, float undef, i8 3)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 %3, i32 32, float %68, float %71, float undef, float undef, i8 3)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 %3, i32 40, float %69, float %72, float undef, float undef, i8 3)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %1, i32 %3, i32 48, i32 %73, i32 %74, i32 %75, i32 undef, i8 7)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %1, i32 %3, i32 60, i32 %76, i32 %77, i32 %78, i32 undef, i8 7)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %1, i32 %3, i32 72, i32 %85, i32 %88, i32 undef, i32 undef, i8 3)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %1, i32 %3, i32 80, i32 %86, i32 %89, i32 undef, i32 undef, i8 3)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %1, i32 %3, i32 88, i32 %87, i32 %90, i32 undef, i32 undef, i8 3)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 0}
!4 = !{null, !5, null, null}
!5 = !{!6}
!6 = !{i32 0, %"class.RWStructuredBuffer<Held>"* undef, !"held", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 96}
!8 = !{void ()* @calculate, !"calculate", null, !4, !9}
!9 = !{i32 0, i64 16, i32 4, !10}
!10 = !{i32 1, i32 1, i32 1}
