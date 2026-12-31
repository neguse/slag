target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.Held = type { [14 x i32] }
%"class.RWStructuredBuffer<Held>" = type { %struct.Held }
%"class.RWStructuredBuffer<float>" = type { float }
%dx.types.Handle = type { i8* }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }

@sums = addrspace(3) global [6 x float] undef, align 4
@found.0 = addrspace(3) global i32 undef, align 4
@found.1 = addrspace(3) global float undef, align 4
@found.2 = addrspace(3) global [2 x i32] undef, align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.flattenedThreadIdInGroup.i32(i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32, %dx.types.Handle, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.bufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8) #2

; Function Attrs: nounwind
declare void @dx.op.bufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8) #2

; Function Attrs: noduplicate nounwind
declare void @dx.op.barrier(i32, i32) #3

define void @main() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 1, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call i32 @dx.op.flattenedThreadIdInGroup.i32(i32 96)  ; FlattenedThreadIdInGroup()
  switch i32 %3, label %33 [
    i32 0, label %4
    i32 1, label %14
  ]

; <label>:4                                       ; preds = %0
  %5 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %2, i32 0, i32 0)  ; BufferLoad(srv,index,wot)
  %6 = extractvalue %dx.types.ResRet.f32 %5, 0
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 0, i32 4, float %6, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  %7 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %2, i32 0, i32 0)  ; BufferLoad(srv,index,wot)
  %8 = extractvalue %dx.types.ResRet.f32 %7, 0
  %9 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %2, i32 1, i32 0)  ; BufferLoad(srv,index,wot)
  %10 = extractvalue %dx.types.ResRet.f32 %9, 0
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 0, i32 28, float %8, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 0, i32 44, float %10, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  %11 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %2, i32 0, i32 0)  ; BufferLoad(srv,index,wot)
  %12 = extractvalue %dx.types.ResRet.f32 %11, 0
  %13 = getelementptr [6 x float], [6 x float] addrspace(3)* @sums, i32 0, i32 0
  store float %12, float addrspace(3)* %13, align 4
  store i32 1, i32 addrspace(3)* @found.0, align 4
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %1, i32 0, i32 48, i32 3, i32 undef, i32 undef, i32 undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  br label %34

; <label>:14                                      ; preds = %0
  %15 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %1, i32 0, i32 0)  ; BufferLoad(srv,index,wot)
  %16 = extractvalue %dx.types.ResRet.f32 %15, 0
  %17 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %1, i32 0, i32 12)  ; BufferLoad(srv,index,wot)
  %18 = extractvalue %dx.types.ResRet.f32 %17, 1
  %19 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %2, i32 1, i32 0)  ; BufferLoad(srv,index,wot)
  %20 = extractvalue %dx.types.ResRet.f32 %19, 0
  %21 = fadd fast float %16, %20
  %22 = fadd fast float %18, %20
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 0, i32 0, float %21, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 0, i32 16, float %22, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  %23 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %2, i32 1, i32 0)  ; BufferLoad(srv,index,wot)
  %24 = extractvalue %dx.types.ResRet.f32 %23, 0
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 0, i32 32, float %24, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  %25 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %2, i32 1, i32 0)  ; BufferLoad(srv,index,wot)
  %26 = extractvalue %dx.types.ResRet.f32 %25, 0
  %27 = getelementptr [6 x float], [6 x float] addrspace(3)* @sums, i32 0, i32 1
  store float %26, float addrspace(3)* %27, align 4
  %28 = getelementptr [6 x float], [6 x float] addrspace(3)* @sums, i32 0, i32 5
  store float %26, float addrspace(3)* %28, align 4
  %29 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %2, i32 0, i32 0)  ; BufferLoad(srv,index,wot)
  %30 = extractvalue %dx.types.ResRet.f32 %29, 0
  %31 = getelementptr [2 x i32], [2 x i32] addrspace(3)* @found.2, i32 0, i32 0
  store i32 1, i32 addrspace(3)* %31, align 4
  %32 = getelementptr [2 x i32], [2 x i32] addrspace(3)* @found.2, i32 0, i32 1
  store i32 2, i32 addrspace(3)* %32, align 4
  store float %30, float addrspace(3)* @found.1, align 4
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %1, i32 0, i32 52, i32 3, i32 undef, i32 undef, i32 undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  br label %34

; <label>:33                                      ; preds = %0
  br label %34

; <label>:34                                      ; preds = %33, %14, %4
  call void @dx.op.barrier(i32 80, i32 9)  ; Barrier(barrierMode)
  %35 = add i32 %3, 1
  %36 = getelementptr [6 x float], [6 x float] addrspace(3)* @sums, i32 0, i32 0
  %37 = load float, float addrspace(3)* %36, align 4
  %38 = getelementptr [6 x float], [6 x float] addrspace(3)* @sums, i32 0, i32 1
  %39 = load float, float addrspace(3)* %38, align 4
  %40 = getelementptr [6 x float], [6 x float] addrspace(3)* @sums, i32 0, i32 2
  %41 = load float, float addrspace(3)* %40, align 4
  %42 = getelementptr [6 x float], [6 x float] addrspace(3)* @sums, i32 0, i32 3
  %43 = load float, float addrspace(3)* %42, align 4
  %44 = getelementptr [6 x float], [6 x float] addrspace(3)* @sums, i32 0, i32 4
  %45 = load float, float addrspace(3)* %44, align 4
  %46 = getelementptr [6 x float], [6 x float] addrspace(3)* @sums, i32 0, i32 5
  %47 = load float, float addrspace(3)* %46, align 4
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 %35, i32 24, float %37, float %39, float %41, float undef, i8 7)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 %35, i32 36, float %43, float %45, float %47, float undef, i8 7)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  %48 = getelementptr [2 x i32], [2 x i32] addrspace(3)* @found.2, i32 0, i32 0
  %49 = load i32, i32 addrspace(3)* %48, align 4
  %50 = getelementptr [2 x i32], [2 x i32] addrspace(3)* @found.2, i32 0, i32 1
  %51 = load i32, i32 addrspace(3)* %50, align 4
  %52 = load i32, i32 addrspace(3)* @found.0, align 4
  %53 = add i32 %49, %52
  %54 = add i32 %51, %52
  %55 = load float, float addrspace(3)* @found.1, align 4
  %56 = fptosi float %55 to i32
  %57 = add i32 %53, %56
  %58 = add i32 %54, %56
  call void @dx.op.bufferStore.i32(i32 69, %dx.types.Handle %1, i32 %35, i32 48, i32 %57, i32 %58, i32 undef, i32 undef, i8 3)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }
attributes #3 = { noduplicate nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!10}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 0}
!4 = !{null, !5, null, null}
!5 = !{!6, !8}
!6 = !{i32 0, %"class.RWStructuredBuffer<Held>"* undef, !"held", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 56}
!8 = !{i32 1, %"class.RWStructuredBuffer<float>"* undef, !"given", i32 0, i32 1, i32 1, i32 12, i1 false, i1 false, i1 false, !9}
!9 = !{i32 1, i32 4}
!10 = !{void ()* @main, !"main", null, !4, !11}
!11 = !{i32 0, i64 16, i32 4, !12}
!12 = !{i32 4, i32 1, i32 1}
